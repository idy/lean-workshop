//! A Journey level: the machine and Kaka on the left, the code and what Lean
//! says on the right, and the cards.

use super::common::{self, card, draw_badge, draw_code, draw_goals, speech, Line, Mark, Style, MONO, MONO_LINE, PAD};
use crate::app::{Game, Msg, Sim};
use crate::art::{self, BRASS, GLOW, INK, OFF, PAPER};
use crate::content::{content, ui, Kind, Lang, Level, Machine};
use crate::fx::Effects;
use crate::play::{Holes, Play, Proof};
use rayui::geom::Rect;
use rayui::prelude::*;
use rayui::shell::Page;

/// Monospaced characters are this wide, as a share of the font size (JuliaMono).
pub const ADVANCE: f32 = 0.52;

pub fn view(g: &Game) -> Page<Msg> {
    let lang = g.lang;
    let Some(session) = &g.session else { return page("").on_back(Msg::Back) };
    let level = session.level();
    let c = content();
    let station = c.journey.stations.iter().find(|s| s.id == level.station);
    let title = match station {
        Some(s) => format!("{} · {}", s.name.get(lang), level.title.get(lang)),
        None => level.title.get(lang).to_string(),
    };
    let (vw, _) = viewport();
    let left_w = (vw * 0.31).clamp(290.0, 560.0);
    let left = column([stage(g), speech(g.say.text.clone(), g.say.mood, 0.0).height(Size::Fixed(common::SPEECH_H))])
        .width(Size::Fixed(left_w))
        .fill_height()
        .gap(12.0);
    let (right, cards) = match &session.play {
        Play::Holes(h) => (holes_panel(g, h), None),
        Play::Proof(p) => (proof_panel(g, p), Some(card_rows(g, p, vw - 2.0 * 26.0))),
    };
    let mut body = column([row([left, right]).fill().gap(12.0)]).gap(12.0).fill();
    if let Some(rows) = cards {
        body = body.children(rows);
    }
    let (tertiary, tertiary_hint) = match level.kind {
        Kind::Proof => (Msg::Undo, "level.undo"),
        _ => (Msg::Try, "level.try"),
    };
    body = body.on_menu(Msg::Hint, ui(lang, "level.hint")).on_tertiary(tertiary, ui(lang, tertiary_hint));
    page(title).key(("level", level.id.as_str())).body(body).on_back_hint(Msg::Back, ui(lang, "level.leave"))
}

/// The machine's stage: the machine as the player last worked it, or one per open goal.
fn stage(g: &Game) -> Element<Msg> {
    let Some(session) = &g.session else { return spacer() };
    let level = session.level();
    let fx = g.fx.clone();
    let lang = g.lang;
    let content: StageContent = match &session.play {
        Play::Holes(_) => StageContent::Machine(g.sim.clone()),
        Play::Proof(p) => StageContent::Goals(p.goals().to_vec(), p.solved),
    };
    let holes = match &session.play {
        Play::Holes(h) => h.choice.iter().enumerate().map(|(i, _)| h.option(i).map(str::to_string)).collect(),
        _ => Vec::new(),
    };
    custom(move |p, r, _| {
        let col = p.colors();
        let now = p.time;
        p.rect(r.x, r.y, r.w, r.h, 16.0, rgb(0x1b1712));
        p.gradient_v(r.x, r.y + r.h * 0.72, r.w, r.h * 0.28, rgb(0x231d16), rgb(0x2e261c));
        p.push_clip(r);
        let (sx, sy) = fx.shake(now);
        let origin = p.origin;
        p.origin = (origin.0 + sx, origin.1 + sy);
        match &content {
            StageContent::Machine(sim) => draw_sim(p, r, level, sim, &holes, lang, now),
            StageContent::Goals(goals, solved) => draw_cases(p, r, level, goals, *solved, &fx, now),
        }
        p.origin = origin;
        fx.draw_stage(p, r, now);
        p.pop_clip();
        let _ = col;
    })
    .fill()
}

enum StageContent {
    Machine(Sim),
    Goals(Vec<String>, bool),
}

fn dir_labels(lang: Lang) -> [&'static str; 4] {
    match lang {
        Lang::Zh => ["北", "东", "南", "西"],
        Lang::En => ["N", "E", "S", "W"],
    }
}

fn draw_sim(p: &mut Painter, r: Rect, level: &Level, sim: &Sim, holes: &[Option<String>], lang: Lang, now: f64) {
    let size = (r.h * 0.62).min(r.w * 0.62);
    let (cx, cy) = (r.cx(), r.y + r.h * 0.46);
    match level.machine {
        Machine::Lamp => art::lamp(p, cx, cy, size, Some(sim.lamp), now),
        Machine::Track => art::track(p, cx, cy, size, sim.right, sim.jam, now),
        Machine::Gate => art::gate(p, cx, cy, size, sim.inputs.0, sim.inputs.1, sim.gate_open),
        Machine::Gremlin => {
            let beaten = sim.beaten_at.map_or(0.0, |at| ((now - at) / 1.2) as f32 + 0.01);
            art::gremlin(p, cx + size * 0.1, cy, size * 0.8, beaten, now);
            // The claim, worked out for the chosen a and b.
            let a = holes.first().cloned().flatten().unwrap_or_else(|| "?".into());
            let b = holes.get(1).cloned().flatten().unwrap_or_else(|| "?".into());
            let line = format!("({a} || {b}) = {a}");
            let w = crate::mono::measure(p, &line, 22.0);
            let y = r.bottom() - 34.0;
            p.rect(r.cx() - w / 2.0 - 10.0, y - 18.0, w + 20.0, 36.0, 8.0, alpha(INK, 0.7));
            crate::mono::text_center(p, &line, r.cx(), y, 22.0, PAPER);
        }
        Machine::Robot => {
            let turn = ((now - sim.turned_at) / 0.4).clamp(0.0, 1.0) as f32;
            let mut from = sim.turned_from;
            let to = sim.facing as f32;
            // Turn the short way round.
            if to - from > 2.0 {
                from += 4.0;
            } else if from - to > 2.0 {
                from -= 4.0;
            }
            let ease = 1.0 - (1.0 - turn).powi(3);
            art::robot(p, cx, cy, size, Some(from + (to - from) * ease), dir_labels(lang), now);
        }
    }
    if level.machine != Machine::Gremlin {
        let tries = ui(lang, "level.try_hint");
        p.text_center(tries, r.cx(), r.bottom() - 22.0, 22.0, Weight::Regular, rgb(0x9c907c));
    }
}

/// The case a goal is about: Lean's `case` tag split at dots.
pub fn case_tags(goal: &str) -> Vec<String> {
    goal.lines()
        .next()
        .and_then(|l| l.strip_prefix("case "))
        .map(|t| t.split('.').map(str::to_string).collect())
        .unwrap_or_default()
}

/// One machine per open goal, spreading out when `cases` splits them.
fn draw_cases(p: &mut Painter, r: Rect, level: &Level, goals: &[String], solved: bool, fx: &Effects, now: f64) {
    let n = goals.len().max(1);
    let cols = if n <= 1 { 1 } else if n <= 4 { 2 } else { 3 };
    let rows = n.div_ceil(cols);
    let cell_w = r.w / cols as f32;
    let cell_h = (r.h - 20.0) / rows as f32;
    let spread = fx.split(now);
    let size = (cell_w.min(cell_h) * 0.66).min(r.h * 0.62);
    for i in 0..n {
        let (gx, gy) = (
            r.x + cell_w * ((i % cols) as f32 + 0.5),
            r.y + 10.0 + cell_h * ((i / cols) as f32 + 0.48),
        );
        let (cx, cy) = (r.cx() + (gx - r.cx()) * spread, r.cy() + (gy - r.cy()) * spread);
        let tags = goals.get(i).map(|g| case_tags(g)).unwrap_or_default();
        let tag = |k: usize| tags.get(k).map(String::as_str);
        match level.machine {
            Machine::Lamp => {
                let on = if solved { Some(true) } else { tag(0).map(|t| t == "true") };
                art::lamp(p, cx, cy, size, on, now);
            }
            Machine::Gate => {
                let a = tag(0).map(|t| t == "true");
                let b = tag(1).map(|t| t == "true");
                art::gate(p, cx, cy, size, a.unwrap_or(false), b.unwrap_or(false), if solved { Some(true) } else { None });
                for (k, v) in [a, b].iter().enumerate() {
                    if v.is_none() && !solved {
                        let x = cx + (k as f32 * 2.0 - 1.0) * size * 0.3;
                        p.text_center("?", x, cy + size * 0.34, size * 0.22, Weight::Display, GLOW);
                    }
                }
            }
            Machine::Robot => {
                let facing = if solved { Some(0.0) } else { tag(0).and_then(art::dir_index).map(|d| d as f32) };
                art::robot(p, cx, cy, size, facing, ["", "", "", ""], now);
            }
            _ => art::lamp(p, cx, cy, size, None, now),
        }
        if !tags.is_empty() && !solved {
            let label = tags.join(" · ");
            let w = crate::mono::measure(p, &label, 20.0) + 16.0;
            let ly = cy + size * 0.5 + 4.0;
            p.rect(cx - w / 2.0, ly, w, 28.0, 8.0, alpha(INK, 0.75));
            crate::mono::text_center(p, &label, cx, ly + 14.0, 20.0, PAPER);
        }
    }
    if solved {
        fx.draw_stamp(p, Rect::new(r.right() - r.w * 0.42, r.y + 8.0, r.w * 0.4, r.h * 0.4), now, "Q.E.D.");
    }
}

/// What a hole's value means on the machine: a lit or dark bulb, or an arrow.
fn draw_meaning(p: &mut Painter, machine: Machine, value: &str, x: f32, cy: f32) {
    match machine {
        Machine::Lamp | Machine::Gate | Machine::Gremlin if value == "true" || value == "false" => {
            let on = value == "true";
            if on {
                p.circle(x, cy, 11.0, alpha(GLOW, 0.35));
            }
            p.circle(x, cy, 7.0, if on { GLOW } else { OFF });
        }
        Machine::Robot => {
            if let Some(d) = art::dir_index(value) {
                let a = d as f32 * std::f32::consts::FRAC_PI_2 - std::f32::consts::FRAC_PI_2;
                let tip = (x + a.cos() * 10.0, cy + a.sin() * 10.0);
                let side = (a.sin() * 6.0, -a.cos() * 6.0);
                let back = (x - a.cos() * 6.0, cy - a.sin() * 6.0);
                p.triangle(tip, (back.0 + side.0, back.1 + side.1), (back.0 - side.0, back.1 - side.1), BRASS);
            }
        }
        _ => {}
    }
}

fn has_meaning(machine: Machine, options: &[String]) -> bool {
    match machine {
        Machine::Lamp | Machine::Gate | Machine::Gremlin => options.iter().all(|o| o == "true" || o == "false"),
        Machine::Robot => options.iter().all(|o| art::dir_index(o).is_some()),
        _ => false,
    }
}

/// The code with its holes as focusable pieces, and Lean's checks below it.
fn holes_panel(g: &Game, h: &Holes) -> Element<Msg> {
    let lang = g.lang;
    let level = h.level;
    let solved = h.solved;
    let mut rows: Vec<Element<Msg>> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut first = true;
    for line in level.shown_code().lines() {
        let mut segs: Vec<Element<Msg>> = Vec::new();
        let mut rest = line;
        while let Some(open) = rest.find('{') {
            let Some(close) = rest[open..].find('}').map(|c| c + open) else { break };
            let Ok(k) = rest[open + 1..close].parse::<usize>() else { break };
            if open > 0 {
                segs.push(code_text(&rest[..open]));
            }
            let value = h.option(k).map(str::to_string);
            let options = &level.holes[k].options;
            let meaning = has_meaning(level.machine, options);
            let longest = options.iter().map(|o| o.chars().count()).max().unwrap_or(1).max(1);
            let w = longest as f32 * MONO * ADVANCE + 16.0 + if meaning { 30.0 } else { 0.0 };
            let interactive = seen.insert(k);
            let machine = level.machine;
            let mut seg = custom(move |p, r, s| {
                let filled = value.is_some();
                let focused = s.focused || (s.selected && interactive);
                let style = Style::Hole { filled, focused };
                let text = value.as_deref().unwrap_or("?");
                let line = Line { parts: vec![(text.to_string(), style)], mark: Mark::None };
                // Reuse the code panel's hole drawing, without its background.
                draw_hole(p, r, &line, focused && interactive, filled, s.pop);
                if meaning {
                    if let Some(v) = &value {
                        draw_meaning(p, machine, v, r.right() - 18.0, r.cy());
                    }
                }
            })
            .size(Size::Fixed(w), Size::Fixed(MONO_LINE));
            if interactive && !solved {
                seg = seg
                    .on_adjust(move |d| Msg::HoleAdjust(k, d))
                    .on_press_hint(Msg::Run, ui(lang, "level.run"))
                    .on_secondary(Msg::Details, ui(lang, "level.details"));
                if first {
                    seg = seg.autofocus();
                    first = false;
                }
            }
            segs.push(seg);
            rest = &rest[close + 1..];
        }
        if !rest.is_empty() || segs.is_empty() {
            segs.push(code_text(rest));
        }
        rows.push(row(segs).height(Size::Fixed(MONO_LINE)).align(Align::Center));
    }
    let code = stack([
        custom(|p, r, _| p.rect(r.x, r.y, r.w, r.h, 12.0, rgb(0x100e0a))).fill(),
        column(rows).padding(Insets::all(PAD)).fill(),
    ])
    .fill();
    let checks = checks_panel(g, h);
    column([code, checks]).gap(12.0).fill()
}

fn code_text(s: &str) -> Element<Msg> {
    let parts = common::highlight(s);
    let w = s.chars().count() as f32 * MONO * ADVANCE;
    custom(move |p, r, _| {
        let mut x = r.x;
        for (text, style) in &parts {
            let c = match style {
                Style::Keyword => rgb(0xd39bf2),
                Style::Dim => rgb(0x8f8574),
                _ => PAPER,
            };
            x += crate::mono::text(p, text, x, r.y + 2.0, MONO, c);
        }
    })
    .size(Size::Fixed(w), Size::Fixed(MONO_LINE))
}

fn draw_hole(p: &mut Painter, r: Rect, line: &Line, focused: bool, filled: bool, pop: f32) {
    let (hx, hy, hw, hh) = (r.x + 2.0, r.y + 1.0, r.w - 4.0, r.h - 2.0);
    if focused {
        p.focus_ring(hx, hy, hw, hh, 6.0, pop);
        p.rect(hx, hy, hw, hh, 6.0, alpha(BRASS, 0.25));
    } else if filled {
        p.outline(hx, hy, hw, hh, 6.0, 2.0, alpha(BRASS, 0.7));
    } else {
        p.outline(hx, hy, hw, hh, 6.0, 2.0, alpha(BRASS, 0.45));
    }
    let text = &line.parts[0].0;
    crate::mono::text(p, text, hx + 6.0, r.y + 2.0, MONO, if filled { rgb(0xf0b26a) } else { rgb(0x8f8574) });
}

fn checks_panel(g: &Game, h: &Holes) -> Element<Msg> {
    let lang = g.lang;
    let level = h.level;
    let last = h.last.clone();
    let code_errors = last.as_ref().is_some_and(|r| !r.result.code.is_empty());
    let n = level.checks.len() + usize::from(code_errors);
    let height = 46.0 + n as f32 * 40.0 + 8.0;
    let says: Vec<String> = level.checks.iter().map(|c| c.say.get(lang).to_string()).collect();
    let title = ui(lang, "level.checks").to_string();
    let code_label = ui(lang, "level.code_error").to_string();
    custom(move |p, r, _| {
        let c = p.colors();
        p.rect(r.x, r.y, r.w, r.h, 12.0, rgb(0x1f1a13));
        p.outline(r.x, r.y, r.w, r.h, 12.0, 2.0, alpha(BRASS, 0.35));
        p.text_mid(&title, r.x + PAD, r.y + 24.0, 22.0, Weight::Bold, c.on_surface_variant);
        let mut y = r.y + 46.0 + 18.0;
        if code_errors {
            draw_badge(p, r.x + PAD, y, Some(false), &code_label, 26.0);
            y += 40.0;
        }
        for (k, say) in says.iter().enumerate() {
            let ok = match &last {
                None => None,
                Some(_) if code_errors => None,
                Some(run) => Some(run.result.checks[k].is_none()),
            };
            let say = p.fit(say, r.w - PAD * 2.0 - 34.0, 26.0, Weight::Regular);
            draw_badge(p, r.x + PAD, y, ok, &say, 26.0);
            y += 40.0;
        }
    })
    .fill_width()
    .height(Size::Fixed(height))
}

/// The proof so far and the open goals.
fn proof_panel(g: &Game, pr: &Proof) -> Element<Msg> {
    let lang = g.lang;
    let level = pr.level;
    let mut lines: Vec<Line> = level.header_lines().iter().map(|l| Line::plain(*l)).collect();
    let refused = pr.refused.as_ref().map(|(c, _)| *c);
    for (i, &card) in pr.steps.iter().enumerate() {
        let mark = if i + 1 == pr.steps.len() { Mark::Ok } else { Mark::None };
        lines.push(Line::plain(format!("  {}", level.cards[card])).mark(mark));
    }
    if let (Some(c), false) = (refused, pr.solved) {
        lines.push(Line::plain(format!("  {}", level.cards[c])).mark(Mark::Bad));
    } else if !pr.solved {
        lines.push(Line { parts: vec![(String::from("  "), Style::Plain)], mark: Mark::Current });
    }
    let goals: Vec<String> = pr.goals().to_vec();
    let solved_label = ui(lang, "goal.solved").to_string();
    let code = custom(move |p, r, _| {
        let t = p.time;
        draw_code(p, r, &lines, common::CODE_LINES, t);
    })
    .fill();
    let goal_h = 34.0 + common::GOAL_LINES as f32 * MONO_LINE + 12.0;
    let goal = custom(move |p, r, _| {
        let t = p.time;
        draw_goals(p, r, &goals, lang, &solved_label, t);
    })
    .fill_width()
    .height(Size::Fixed(goal_h));
    column([code, goal]).gap(12.0).fill()
}

/// The cards in rows that fit the screen's width.
fn card_rows(g: &Game, pr: &Proof, width: f32) -> Vec<Element<Msg>> {
    let lang = g.lang;
    let level = pr.level;
    let refused = pr.refused.as_ref().map(|(c, _)| *c);
    let mut rows: Vec<Vec<Element<Msg>>> = vec![Vec::new()];
    let mut used = 0.0;
    for (i, label) in level.cards.iter().enumerate() {
        let w = label.chars().count() as f32 * MONO * ADVANCE + 44.0 + 12.0;
        if used + w > width && !rows.last().unwrap().is_empty() {
            rows.push(Vec::new());
            used = 0.0;
        }
        used += w;
        let mut el = card(label.clone(), Msg::Card(i), refused == Some(i), label.starts_with("rw ["))
            .on_press_hint(Msg::Card(i), ui(lang, "level.use_card"))
            .on_secondary(Msg::Details, ui(lang, "level.details"));
        if i == 0 {
            el = el.autofocus();
        }
        if pr.solved {
            el = el.disabled(true);
        }
        rows.last_mut().unwrap().push(el);
    }
    rows.into_iter().map(|r| row(r).gap(12.0).fill_width().justify(Justify::Center)).collect()
}

/// A wrapped block of monospaced Lean text for dialogs.
fn mono_block(body: &str, size: f32) -> Element<Msg> {
    let content_w = ((viewport().0 - 80.0).min(680.0) - 76.0).max(200.0);
    let cols = ((content_w / (size * ADVANCE)).floor() as usize).max(20);
    let lines: Vec<String> = body.lines().flat_map(|l| common::wrap_code(l, cols)).collect();
    let line_h = size * 1.35;
    let height = (lines.len().max(1) as f32) * line_h;
    custom(move |p, r, _| {
        let fg = p.colors().on_surface;
        let mut y = r.y;
        for line in &lines {
            crate::mono::text(p, line, r.x, y, size, fg);
            y += line_h;
        }
    })
    .fill_width()
    .height(Size::Fixed(height))
}

/// Lean's own words, and all the goals.
pub fn details(g: &Game) -> Element<Msg> {
    let lang = g.lang;
    let mut content: Vec<Element<Msg>> = Vec::new();
    let mut lean_lines: Vec<String> = Vec::new();
    if let Some(l) = &g.say.lean {
        lean_lines.push(l.clone());
    }
    let mut goals: Vec<String> = Vec::new();
    match (g.nav.top(), &g.session) {
        (crate::app::Route::Level, Some(s)) => match &s.play {
            Play::Proof(p) => goals = p.goals().to_vec(),
            Play::Holes(h) => {
                if let Some(run) = &h.last {
                    lean_lines = run.result.code.clone();
                    lean_lines.extend(run.result.checks.iter().flatten().cloned());
                }
            }
        },
        (crate::app::Route::Exhibit, _) => {
            if let Some(data) = crate::views::museum::exhibit_states(g.exhibit) {
                goals = data.get(g.step).cloned().unwrap_or_default();
            }
        }
        _ => {}
    }
    content.push(text(ui(lang, "details.lean")).style(Type::BodyStrong));
    if lean_lines.is_empty() {
        content.push(text(ui(lang, "details.no_message")).role(Role::OnSurfaceVariant).wrap().fill_width());
    }
    for l in lean_lines {
        content.push(mono_block(&l, 24.0));
    }
    content.push(text(ui(lang, "details.goals")).style(Type::BodyStrong));
    if goals.is_empty() {
        content.push(text(ui(lang, "goal.none")).role(Role::OnSurfaceVariant));
    }
    for (i, goal) in goals.iter().enumerate() {
        content.push(text(format!("{} {}", ui(lang, "details.goal"), i + 1)).role(Role::Primary));
        content.push(mono_block(goal, 24.0));
    }
    dialog(ui(lang, "details.title"), "")
        .content(column(content).gap(10.0).fill_width())
        .action(ui(lang, "common.close"), Msg::CloseOverlay)
        .on_back(Msg::CloseOverlay)
        .into()
}

/// A level is done: the stamp, the stars and what it taught.
pub fn solved(g: &Game, stars: u8) -> Element<Msg> {
    let lang = g.lang;
    let Some(s) = &g.session else { return spacer() };
    let level = s.level();
    let fx = g.fx.clone();
    let last = g.level_index + 1 >= content().journey.levels.len();
    let art = custom(move |p, r, _| {
        let now = p.time;
        let stamp = Rect::new(r.x, r.y, r.h * 1.1, r.h);
        fx.draw_stamp(p, stamp, now, "Q.E.D.");
        common::draw_stars(p, r.x + r.h * 1.1 + 90.0, r.cy(), 44.0, stars);
    })
    .fill_width()
    .height(Size::Fixed(150.0));
    let confetti_fx = g.fx.clone();
    // rayui lays actions out right to left and focuses the first: the next level.
    let next = if last { ui(lang, "solved.finish") } else { ui(lang, "solved.next") };
    let d = dialog(ui(lang, "solved.title"), level.lesson.get(lang))
        .content(art)
        .action(next, Msg::NextLevel)
        .action(ui(lang, "solved.replay"), Msg::Replay)
        .action(ui(lang, "solved.stay"), Msg::CloseOverlay);
    let sheet: Element<Msg> = d.on_back(Msg::CloseOverlay).into();
    let confetti = custom(move |p, r, _| {
        let now = p.time;
        confetti_fx.draw_confetti(p, r.w, r.h, now);
    })
    .fill();
    stack([sheet, confetti]).fill()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_tags_follow_lean() {
        assert_eq!(case_tags("case true.false\n⊢ both true false = both false true"), ["true", "false"]);
        assert!(case_tags("b : Bool\n⊢ press (press b) = b").is_empty());
    }

    #[test]
    fn every_level_has_lean_data_and_cards_match_edges() {
        for level in &content().journey.levels {
            match content().lean.levels.get(&level.id) {
                Some(crate::content::LevelData::Graph { nodes }) => {
                    assert!(nodes.iter().all(|n| n.edges.is_empty() || n.edges.len() == level.cards.len()), "{}", level.id);
                }
                Some(crate::content::LevelData::Variants { sizes, variants }) => {
                    assert_eq!(sizes.len(), level.holes.len(), "{}", level.id);
                    assert_eq!(variants.len(), sizes.iter().product::<usize>(), "{}", level.id);
                }
                None => panic!("{} has no Lean data: run scripts/lean-gen.py", level.id),
            }
        }
    }
}
