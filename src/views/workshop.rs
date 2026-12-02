//! The Workshop: the player's projects, and the editor for one.

use super::common::{card, draw_code, draw_goals, Line, Mark, MONO_LINE};
use crate::app::{Game, Msg};
use crate::content::{ui, Lang};
use crate::workshop::{Card, Outcome, Project};
use rayui::prelude::*;
use rayui::shell::Page;

pub const MAX_PROJECTS: usize = 8;

fn verdict(p: &Project, lang: Lang) -> String {
    match (p.outcome(), p.counterexample()) {
        (Outcome::Proved, _) => ui(lang, "workshop.proved").to_string(),
        (_, Some(v)) => ui(lang, "workshop.counter").replace("{x}", &p.name(v, lang)),
        _ => ui(lang, "workshop.holds").to_string(),
    }
}

fn preset_name(p: &Project, lang: Lang) -> &'static str {
    match lang {
        Lang::En => p.preset().en,
        Lang::Zh => p.preset().zh,
    }
}

pub fn list(g: &Game) -> Page<Msg> {
    let lang = g.lang;
    let mut rows: Vec<Element<Msg>> = vec![text(ui(lang, "workshop.blurb")).role(Role::OnSurfaceVariant).wrap().fill_width()];
    for (i, p) in g.save.projects.iter().enumerate() {
        let label = format!("{} · {}", preset_name(p, lang), p.property.describe(lang));
        rows.push(
            list_row(label)
                .detail(verdict(p, lang))
                .chevron()
                .on_press_hint(Msg::OpenProject(i), ui(lang, "workshop.open"))
                .fill_width(),
        );
    }
    if g.save.projects.len() < MAX_PROJECTS {
        let mut b = button(ui(lang, "workshop.new")).icon(Icon::Gear).on_press(Msg::NewProject);
        if g.save.projects.is_empty() {
            b = b.autofocus();
        }
        rows.push(row([b]).fill_width());
    }
    page(ui(lang, "map.workshop")).body(column(rows).gap(10.0).fill().scroll()).on_back(Msg::Back)
}

pub fn editor(g: &Game) -> Page<Msg> {
    let lang = g.lang;
    let Some(p) = g.save.projects.get(g.project) else { return page("").on_back(Msg::Back) };
    let outcome = p.outcome();
    let proved = outcome == Outcome::Proved;
    let mut left: Vec<Element<Msg>> = vec![
        section(ui(lang, "workshop.type")),
        list_row(ui(lang, "workshop.kind")).choice(preset_name(p, lang)).on_adjust(Msg::Preset).autofocus().fill_width(),
        list_row(ui(lang, "workshop.count")).choice(p.count.to_string()).on_adjust(Msg::Count).fill_width(),
        section(ui(lang, "workshop.rules")),
    ];
    for v in 0..p.count {
        left.push(
            list_row(format!("next {}", p.name(v, lang)))
                .choice(p.name(p.apply(v), lang))
                .on_adjust(move |d| Msg::Rule(v, d))
                .on_secondary(Msg::Rename(v), ui(lang, "workshop.rename"))
                .fill_width(),
        );
    }
    left.push(section(ui(lang, "workshop.property")));
    left.push(list_row(p.property.describe(lang)).choice("").on_adjust(Msg::Prop).fill_width());
    left.push(section(ui(lang, "workshop.proof")));
    let cards: Vec<Element<Msg>> = Card::ALL
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let el = card(c.lean().to_string(), Msg::WCard(i), false, false)
                .on_press_hint(Msg::WCard(i), ui(lang, "level.use_card"));
            if proved {
                el.disabled(true)
            } else {
                el
            }
        })
        .collect();
    let mut it = cards.into_iter();
    let first: Vec<Element<Msg>> = it.by_ref().take(3).collect();
    left.push(row(first).gap(10.0).fill_width());
    left.push(row(it.collect::<Vec<_>>()).gap(10.0).fill_width());
    left.push(
        row([
            button(ui(lang, "workshop.export")).icon(Icon::Storage).on_press(Msg::Export),
            button(ui(lang, "workshop.delete")).button_style(ButtonStyle::Text).on_press(Msg::DeleteAsk),
        ])
        .gap(12.0)
        .fill_width(),
    );
    let (vw, _) = viewport();
    let left_w = (vw * 0.42).clamp(380.0, 640.0);
    let left = column(left).gap(8.0).width(Size::Fixed(left_w)).fill_height().scroll();
    // The project in Lean, as it would be exported.
    let wrap = |s: &str| super::common::wrap_code(s, super::common::COLUMNS);
    let mut lines: Vec<Line> = p.lean_definitions().lines().flat_map(wrap).map(Line::plain).collect();
    lines.extend(p.theorem_header().lines().flat_map(wrap).map(Line::plain));
    let refused = matches!(outcome, Outcome::Refused(..));
    for (i, c) in p.proof.iter().enumerate() {
        let mark = if i + 1 == p.proof.len() { Mark::Ok } else { Mark::None };
        lines.push(Line::plain(format!("  {}", c.lean())).mark(mark));
    }
    if !proved && !refused {
        lines.push(Line { parts: vec![("  ".into(), super::common::Style::Plain)], mark: Mark::Current });
    }
    let goals: Vec<String> = match &outcome {
        Outcome::Open(gs) => gs.iter().map(|g| p.goal_text(*g)).collect(),
        _ => Vec::new(),
    };
    let solved_label = ui(lang, "goal.solved").to_string();
    let code = custom(move |pa, r, _| {
        let t = pa.time;
        draw_code(pa, r, &lines, 12, t);
    })
    .fill();
    let fx = g.fx.clone();
    let goal_h = 34.0 + 4.0 * MONO_LINE + 12.0;
    let goal = custom(move |pa, r, _| {
        let t = pa.time;
        draw_goals(pa, r, &goals, lang, &solved_label, t);
        fx.draw_stage(pa, r, t);
    })
    .fill_width()
    .height(Size::Fixed(goal_h));
    let verdict = text(format!("{} {}", ui(lang, "workshop.checker"), verdict(p, lang)))
        .role(Role::OnSurfaceVariant)
        .style(Type::Caption)
        .wrap()
        .fill_width();
    let right = column([code, goal, verdict]).gap(10.0).fill();
    let confetti_fx = g.fx.clone();
    let confetti = custom(move |pa, r, _| {
        let t = pa.time;
        confetti_fx.draw_confetti(pa, r.w, r.h, t);
    })
    .fill();
    let body = stack([row([left, right]).gap(14.0).fill(), confetti])
        .fill()
        .on_tertiary(Msg::WUndo, ui(lang, "level.undo"));
    page(format!("{} · {}", ui(lang, "map.workshop"), preset_name(p, lang))).body(body).on_back(Msg::Back)
}
