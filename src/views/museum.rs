//! The Museum: halls of exhibits, and an exhibit's proof played step by step.

use super::common::{draw_code, draw_goals, speech, Line, Mark, Style, MONO_LINE};
use crate::app::{Game, Msg};
use crate::art::{self, BRASS, BRASS_DARK, PAPER};
use crate::content::{content, ui};
use rayui::prelude::*;
use rayui::shell::Page;

pub fn exhibit_states(index: usize) -> Option<&'static Vec<Vec<String>>> {
    let ex = content().museum.exhibits.get(index)?;
    content().lean.exhibits.get(&ex.id).map(|d| &d.states)
}

pub fn view(g: &Game) -> Page<Msg> {
    let lang = g.lang;
    let c = content();
    let tab = g.museum_tab.min(c.museum.halls.len() - 1);
    let hall = &c.museum.halls[tab];
    let mut rows: Vec<Element<Msg>> =
        vec![text(hall.blurb.get(lang)).role(Role::OnSurfaceVariant).wrap().fill_width()];
    for (i, ex) in c.museum.exhibits.iter().enumerate().filter(|(_, e)| e.hall == hall.id) {
        let seen = g.save.seen.contains(&ex.id);
        let mut row = list_row(ex.title.get(lang))
            .detail(ex.plain.get(lang))
            .on_press_hint(Msg::OpenExhibit(i), ui(lang, "museum.open"));
        row = if seen { row.checked(true) } else { row.value(ui(lang, "museum.new")) };
        rows.push(row.fill_width());
    }
    page(ui(lang, "map.museum"))
        .key(("museum", tab))
        .tabs(c.museum.halls.iter().map(|h| h.name.get(lang).to_string()).collect(), tab, Msg::MuseumTab)
        .body(column(rows).gap(10.0).fill().scroll())
        .on_back(Msg::Back)
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn exhibit(g: &Game) -> Page<Msg> {
    let lang = g.lang;
    let c = content();
    let Some(ex) = c.museum.exhibits.get(g.exhibit) else { return page("").on_back(Msg::Back) };
    let states = exhibit_states(g.exhibit).cloned().unwrap_or_default();
    let step = g.step.min(ex.steps.len());
    let total = ex.steps.len();
    let done = step == total;
    let say = if step == 0 {
        ex.plain.get(lang).to_string()
    } else {
        ex.steps[step - 1].say.get(lang).to_string()
    };
    let say = if done { format!("{say} {}", ui(lang, "museum.qed")) } else { say };
    let mut lines: Vec<Line> = ex.header_lines().iter().map(|l| Line::plain(*l)).collect();
    for (i, s) in ex.steps.iter().take(step).enumerate() {
        let mark = if i + 1 == step { Mark::Ok } else { Mark::None };
        lines.push(Line::plain(format!("  {}", s.tac)).mark(mark));
    }
    if !done {
        lines.push(Line { parts: vec![("  ".into(), Style::Plain)], mark: Mark::Current });
    }
    let goals = states.get(step).cloned().unwrap_or_default();
    let solved_label = ui(lang, "goal.solved").to_string();
    let progress_label = ui(lang, "museum.step").replace("{n}", &step.to_string()).replace("{m}", &total.to_string());
    let core = ex.core.clone();
    let core_label = ui(lang, "museum.core").to_string();
    let code = custom(move |p, r, s| {
        let t = p.time;
        draw_code(p, r, &lines, 9, t);
        if s.focused {
            p.focus_ring(r.x, r.y, r.w, r.h, 12.0, s.pop);
        }
        let w = p.measure(&progress_label, 22.0, Weight::Bold) + 20.0;
        p.rect(r.right() - w - 8.0, r.y + 8.0, w, 32.0, 16.0, alpha(BRASS, 0.25));
        p.text_center(&progress_label, r.right() - 8.0 - w / 2.0, r.y + 24.0, 22.0, Weight::Bold, PAPER);
        if let Some(core) = &core {
            let label = format!("{core_label} {core}");
            p.text_right(&label, r.right() - 14.0, r.bottom() - 20.0, 20.0, Weight::Mono, rgb(0x8f8574));
        }
    })
    .fill()
    .autofocus()
    .on_adjust(Msg::Step)
    .on_press_hint(Msg::Step(1), ui(lang, "museum.next"))
    .on_secondary(Msg::Details, ui(lang, "level.details"));
    let goal_h = 34.0 + 5.0 * MONO_LINE + 12.0;
    let goal = custom(move |p, r, _| {
        let t = p.time;
        draw_goals(p, r, &goals, lang, &solved_label, t);
    })
    .fill_width()
    .height(Size::Fixed(goal_h));
    let illustration = ex.illustration.clone();
    let (step_from, step_at) = (g.step_from, g.step_at);
    let fx = g.fx.clone();
    let pic = custom(move |p, r, _| {
        let now = p.time;
        p.rect(r.x, r.y, r.w, r.h, 16.0, rgb(0x1b1712));
        p.push_clip(r);
        let anim = ease(((now - step_at) / 0.7) as f32);
        let at = step_from as f32 + (step as f32 - step_from as f32) * anim;
        let frac = at / total.max(1) as f32;
        let inner = r.grow(-18.0);
        match illustration.as_deref() {
            Some("domino") => art::dominoes(p, inner.x, inner.y, inner.w, inner.h, frac * 7.0, true),
            Some("gauss") => {
                let join = ((at - 3.0) / (total as f32 - 3.0)).clamp(0.0, 1.0);
                art::staircases(p, inner.x, inner.y, inner.w, inner.h * 0.86, 4, join);
                let caption = if join >= 1.0 { "2 · (1+2+3+4) = 4 × 5" } else { "1+2+3+4" };
                p.text_center(caption, inner.cx(), inner.bottom() - 16.0, 24.0, Weight::Mono, PAPER);
            }
            Some("barber") => art::barber(p, inner.x, inner.y, inner.w, inner.h, step, now),
            _ => {
                // One more gear joins the machine with every step.
                let n = (at.ceil() as usize).clamp(1, 6);
                let r0 = inner.h.min(inner.w) * 0.16;
                for i in 0..n {
                    let x = inner.x + inner.w * (0.2 + 0.14 * i as f32);
                    let y = inner.cy() + if i % 2 == 0 { -r0 * 0.5 } else { r0 * 0.7 };
                    let dir = if i % 2 == 0 { 1.0 } else { -1.0 };
                    let c = if i + 1 == n { BRASS } else { BRASS_DARK };
                    art::gear(p, x, y, r0 * 0.8, 9, dir * (now as f32 * 0.6) + i as f32, c);
                }
            }
        }
        if done {
            fx.draw_stamp(p, rayui::geom::Rect::new(r.right() - r.w * 0.4, r.y + 6.0, r.w * 0.38, r.h * 0.38), now, "Q.E.D.");
        }
        p.pop_clip();
    })
    .fill();
    let (vw, _) = viewport();
    let left_w = (vw * 0.33).clamp(300.0, 600.0);
    let mood = if done { art::Mood::Happy } else { art::Mood::Idle };
    let left = column([pic, speech(say, mood, 0.0).height(Size::Fixed(super::common::SPEECH_H))])
        .width(Size::Fixed(left_w))
        .fill_height()
        .gap(12.0);
    let right = column([code, goal]).gap(12.0).fill();
    let body = row([left, right]).gap(12.0).fill().on_tertiary(Msg::Step(-1), ui(lang, "museum.prev"));
    page(ex.title.get(lang)).key(("exhibit", ex.id.as_str())).body(body).on_back(Msg::Back)
}
