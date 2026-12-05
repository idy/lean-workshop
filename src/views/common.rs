//! Parts several screens share: the code panel, the goal panel, cards, stars
//! and Kaka's speech.

use crate::app::Msg;
use crate::art::{self, BRASS, BRASS_LIGHT, INK, OK, PAPER};
use crate::content::{ui, Lang};
use rayui::geom::Rect;
use rayui::paint::Painter;
use rayui::platform::fonts::Weight;
use rayui::prelude::*;
use rayui::ffi::Color;

/// Lean code size, in logical units (18 px on a 640×480 screen).
pub const MONO: f32 = 27.0;
pub const MONO_LINE: f32 = 35.0;
/// Lines the code panel shows before it scrolls to the latest ones.
pub const CODE_LINES: usize = 8;
/// Lines the goal panel shows before it folds hypotheses away.
pub const GOAL_LINES: usize = 5;
pub const PAD: f32 = 14.0;
/// Kaka's speech: its box height, face size and text size, in logical units.
pub const SPEECH_H: f32 = 184.0;
pub const SPEECH_FACE: f32 = 56.0;
pub const SPEECH_SIZE: f32 = 24.0;
pub const SPEECH_LINE: f32 = SPEECH_SIZE * 1.3;

/// The width Kaka's text gets in a speech box `box_w` wide.
pub fn speech_text_width(box_w: f32) -> f32 {
    box_w - SPEECH_FACE - 26.0 - 14.0
}

/// How many lines fit in the speech box.
pub fn speech_lines() -> usize {
    ((SPEECH_H - 20.0) / SPEECH_LINE).floor() as usize
}

/// Breaks `text` into lines no wider than `max_w`, keeping CJK closing
/// punctuation off line starts.
pub fn wrap_text(m: &mut dyn rayui::paint::Measure, text: &str, max_w: f32, size: f32, weight: Weight) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut tokens: Vec<String> = Vec::new();
        let mut word = String::new();
        for c in para.chars() {
            if c.is_ascii_alphanumeric() || "'-./<>_@:,;!?)]}\"".contains(c) {
                word.push(c);
            } else if "，。！？、；：）」』》".contains(c) && (!word.is_empty() || !tokens.is_empty()) {
                if !word.is_empty() {
                    tokens.push(std::mem::take(&mut word));
                }
                tokens.last_mut().unwrap().push(c);
            } else {
                if !word.is_empty() {
                    tokens.push(std::mem::take(&mut word));
                }
                tokens.push(c.to_string());
            }
        }
        if !word.is_empty() {
            tokens.push(word);
        }
        let tokens: Vec<String> = tokens
            .into_iter()
            .flat_map(|tok| {
                if m.text_width(&tok, size, weight) <= max_w {
                    return vec![tok];
                }
                let mut parts = vec![String::new()];
                for c in tok.chars() {
                    let last = parts.last_mut().unwrap();
                    let mut next = last.clone();
                    next.push(c);
                    if !last.is_empty() && m.text_width(&next, size, weight) > max_w {
                        parts.push(c.to_string());
                    } else {
                        *last = next;
                    }
                }
                parts
            })
            .collect();
        let mut line = String::new();
        for tok in tokens {
            let candidate = format!("{line}{tok}");
            if !line.is_empty() && m.text_width(candidate.trim_end(), size, weight) > max_w {
                lines.push(line.trim_end().to_string());
                line = tok.trim_start().to_string();
            } else {
                line = candidate;
            }
        }
        lines.push(line.trim_end().to_string());
    }
    lines
}

/// Breaks a line of code longer than `cols` characters at spaces, indenting what follows.
pub fn wrap_code(line: &str, cols: usize) -> Vec<String> {
    let indent = line.chars().take_while(|c| *c == ' ').count();
    let mut out = Vec::new();
    let mut rest: Vec<char> = line.chars().collect();
    let mut first = true;
    while rest.len() > cols {
        let lead = if first { indent } else { indent + 4 };
        let cut = (lead + 1..=cols).rev().find(|&i| rest[i] == ' ').unwrap_or(cols);
        out.push(rest[..cut].iter().collect::<String>().trim_end().to_string());
        let tail: String = rest[cut..].iter().collect::<String>().trim_start().to_string();
        rest = format!("{}{tail}", " ".repeat(indent + 4)).chars().collect();
        first = false;
    }
    out.push(rest.iter().collect());
    out
}

/// The columns the code and goal panels hold at 640×480.
pub const COLUMNS: usize = 34;

/// How a piece of code is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    Plain,
    Keyword,
    /// A hole: empty, chosen, focused.
    Hole { filled: bool, focused: bool },
    Dim,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    None,
    /// The line being written or the step just made.
    Current,
    Ok,
    Bad,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub parts: Vec<(String, Style)>,
    pub mark: Mark,
}

impl Line {
    pub fn plain(s: impl Into<String>) -> Line {
        Line { parts: highlight(&s.into()), mark: Mark::None }
    }

    pub fn mark(mut self, m: Mark) -> Line {
        self.mark = m;
        self
    }
}

const KEYWORDS: [&str; 14] = [
    "def", "theorem", "example", "inductive", "where", "by", "fun", "deriving", "cases", "rfl", "intro", "exact", "rw",
    "decide",
];

/// Splits a line of Lean into keywords and the rest, for a little colour.
pub fn highlight(s: &str) -> Vec<(String, Style)> {
    if let Some(i) = s.find("--") {
        let mut out = highlight(&s[..i]);
        out.push((s[i..].to_string(), Style::Dim));
        return out;
    }
    let mut out: Vec<(String, Style)> = Vec::new();
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut Vec<(String, Style)>| {
        if word.is_empty() {
            return;
        }
        let style = if KEYWORDS.contains(&word.as_str()) { Style::Keyword } else { Style::Plain };
        match out.last_mut() {
            Some((s, st)) if *st == style => s.push_str(word),
            _ => out.push((word.clone(), style)),
        }
        word.clear();
    };
    for c in s.chars() {
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            match out.last_mut() {
                Some((s, Style::Plain)) => s.push(c),
                _ => out.push((c.to_string(), Style::Plain)),
            }
        }
    }
    flush(&mut word, &mut out);
    out
}

fn style_color(s: Style) -> Color {
    match s {
        Style::Plain => PAPER,
        Style::Keyword => rgb(0xd39bf2),
        Style::Hole { .. } => rgb(0xf0b26a),
        Style::Dim => rgb(0x8f8574),
    }
}

/// Draws code lines in `r`, the last `max` of them when there are more.
pub fn draw_code(p: &mut Painter, r: Rect, lines: &[Line], max: usize, t: f64) {
    let c = p.colors();
    p.rect(r.x, r.y, r.w, r.h, 12.0, rgb(0x100e0a));
    p.push_clip(r);
    // Never more lines than the panel holds: the latest ones stay in view.
    let fits = (((r.h - PAD * 2.0) / MONO_LINE).floor() as usize).max(1);
    let max = max.min(fits);
    let skip = lines.len().saturating_sub(max);
    let max = if skip > 0 { max.saturating_sub(1).max(1) } else { max };
    let skip = lines.len().saturating_sub(max);
    let mut y = r.y + PAD - 2.0;
    if skip > 0 {
        crate::mono::text(p, "⋮", r.x + PAD, y, MONO, c.faint);
        y += MONO_LINE * 0.7;
    }
    for line in &lines[skip..] {
        let band = match line.mark {
            Mark::None => None,
            Mark::Current => Some(alpha(BRASS, 0.16)),
            Mark::Ok => Some(alpha(OK, 0.16)),
            Mark::Bad => Some(alpha(art::BAD, 0.18)),
        };
        if let Some(b) = band {
            p.rect(r.x + 6.0, y - 2.0, r.w - 12.0, MONO_LINE, 6.0, b);
        }
        let mut x = r.x + PAD;
        for (text, style) in &line.parts {
            let w = crate::mono::measure(p, text, MONO);
            if let Style::Hole { filled, focused } = style {
                let pad = 4.0;
                let (hx, hy, hw, hh) = (x - pad, y - 1.0, w + pad * 2.0, MONO_LINE - 2.0);
                if *focused {
                    let pulse = 0.5 + 0.5 * (t * 4.0).sin() as f32;
                    p.rect(hx, hy, hw, hh, 6.0, alpha(BRASS, 0.22 + 0.12 * pulse));
                    p.outline(hx, hy, hw, hh, 6.0, 2.5, BRASS_LIGHT);
                } else if *filled {
                    p.outline(hx, hy, hw, hh, 6.0, 2.0, alpha(BRASS, 0.7));
                } else {
                    dashed(p, hx, hy, hw, hh, BRASS);
                }
            }
            crate::mono::text(p, text, x, y + 2.0, MONO, style_color(*style));
            x += w;
        }
        if line.mark == Mark::Current && ((t * 2.0) as i64) % 2 == 0 {
            p.rect(x + 2.0, y + 4.0, 3.0, MONO_LINE - 10.0, 1.0, BRASS_LIGHT);
        }
        y += MONO_LINE;
    }
    p.pop_clip();
}

fn dashed(p: &Painter, x: f32, y: f32, w: f32, h: f32, c: Color) {
    let dash: f32 = 7.0;
    let mut dx = 0.0;
    while dx < w {
        let len = dash.min(w - dx);
        p.rect(x + dx, y, len, 2.0, 0.0, c);
        p.rect(x + dx, y + h - 2.0, len, 2.0, 0.0, c);
        dx += dash * 2.0;
    }
    let mut dy = 0.0;
    while dy < h {
        let len = dash.min(h - dy);
        p.rect(x, y + dy, 2.0, len, 0.0, c);
        p.rect(x + w - 2.0, y + dy, 2.0, len, 0.0, c);
        dy += dash * 2.0;
    }
}

/// The lines of one goal that fit in `max`: the case line, the target, and as
/// many hypotheses as fit, nearest the target first. Also how many were left out.
pub fn fold_goal(goal: &str, max: usize) -> (Vec<String>, usize) {
    let wrapped: Vec<String> = goal.lines().flat_map(|l| wrap_code(l, COLUMNS)).collect();
    let lines: Vec<&str> = wrapped.iter().map(String::as_str).collect();
    if lines.len() <= max {
        return (lines.iter().map(|s| s.to_string()).collect(), 0);
    }
    let target_at = lines.iter().position(|l| l.starts_with('⊢')).unwrap_or(lines.len());
    let (head, target) = lines.split_at(target_at);
    let case: Vec<&str> = head.iter().take_while(|l| l.starts_with("case ")).copied().collect();
    let hyps = &head[case.len()..];
    // Hypotheses can span lines: a line starting with a space continues the one above.
    let mut groups: Vec<Vec<&str>> = Vec::new();
    for l in hyps {
        if l.starts_with(' ') && !groups.is_empty() {
            groups.last_mut().unwrap().push(l);
        } else {
            groups.push(vec![l]);
        }
    }
    let mut room = max.saturating_sub(case.len() + target.len() + 1);
    let mut kept: Vec<&Vec<&str>> = Vec::new();
    for g in groups.iter().rev() {
        if g.len() <= room {
            room -= g.len();
            kept.push(g);
        } else {
            break;
        }
    }
    let hidden = groups.len() - kept.len();
    let mut out: Vec<String> = case.iter().map(|s| s.to_string()).collect();
    out.push(String::from("⋯"));
    for g in kept.iter().rev() {
        out.extend(g.iter().map(|s| s.to_string()));
    }
    out.extend(target.iter().map(|s| s.to_string()));
    if out.len() > max {
        // The target alone is too long: keep its start.
        let keep = out.len() - max;
        out.drain(1..1 + keep.min(out.len() - 1));
    }
    (out, hidden)
}

/// The goal panel: the first open goal, folded to fit, and the others counted.
pub fn draw_goals(p: &mut Painter, r: Rect, goals: &[String], lang: Lang, solved_label: &str, t: f64) {
    let c = p.colors();
    p.rect(r.x, r.y, r.w, r.h, 12.0, rgb(0x1f1a13));
    p.outline(r.x, r.y, r.w, r.h, 12.0, 2.0, alpha(BRASS, 0.35));
    let title_h = 34.0;
    let label = if goals.is_empty() {
        ui(lang, "goal.none").to_string()
    } else {
        ui(lang, "goal.title").replace("{n}", &goals.len().to_string())
    };
    p.text_mid(&label, r.x + PAD, r.y + title_h / 2.0 + 4.0, 22.0, Weight::Bold, c.on_surface_variant);
    if goals.len() > 1 {
        // One dot per goal: the first is the one shown.
        for i in 0..goals.len().min(8) {
            let x = r.right() - PAD - 8.0 - i as f32 * 20.0;
            let on = i == goals.len().min(8) - 1;
            p.circle(x, r.y + title_h / 2.0 + 4.0, 6.0, if on { BRASS } else { alpha(BRASS, 0.35) });
        }
    }
    let body = Rect::new(r.x, r.y + title_h, r.w, r.h - title_h);
    p.push_clip(body);
    match goals.first() {
        None => {
            let pulse = 0.5 + 0.5 * (t * 3.0).sin() as f32;
            p.text_center(solved_label, body.cx(), body.cy(), 34.0, Weight::Display, mix(OK, PAPER, 0.22 * pulse));
        }
        Some(goal) => {
            let max = ((body.h - 8.0) / MONO_LINE).floor().max(1.0) as usize;
            let (lines, hidden) = fold_goal(goal, max);
            let mut y = body.y + 2.0;
            for l in &lines {
                let color = if l.starts_with('⊢') {
                    BRASS_LIGHT
                } else if l.starts_with("case ") || l == "⋯" {
                    c.faint
                } else {
                    PAPER
                };
                let shown = if l == "⋯" && hidden > 0 { format!("⋯ +{hidden}") } else { l.clone() };
                crate::mono::text(p, &shown, body.x + PAD, y, MONO, color);
                y += MONO_LINE;
            }
        }
    }
    p.pop_clip();
}

/// A tactic card: Lean on a chip, with the focus ring and a flash when refused.
pub fn card(label: String, focused_msg: Msg, refused: bool, lemma: bool) -> Element<Msg> {
    let width = label.chars().count() as f32 * MONO * super::level::ADVANCE + 44.0;
    custom(move |p, r, s| {
        let c = p.colors();
        if s.focused {
            p.focus_ring(r.x, r.y, r.w, r.h, 12.0, s.pop);
        }
        let bg = if refused { mix(c.surface_variant, art::BAD, 0.35) } else if s.focused { c.surface_variant } else { c.surface };
        p.shadow(r.x, r.y, r.w, r.h, 12.0, 4.0, 0.4);
        p.rect(r.x, r.y, r.w, r.h, 12.0, bg);
        p.rect(r.x, r.y, 6.0, r.h, 3.0, if lemma { art::TEAL } else { BRASS });
        let fg = if s.disabled { c.faint } else { PAPER };
        crate::mono::text_mid(p, &label, r.x + 22.0, r.cy(), MONO, fg);
    })
    .size(Size::Fixed(width), Size::Fixed(54.0))
    .on_press(focused_msg)
}

/// Up to three stars, filled for those earned.
pub fn draw_stars(p: &Painter, cx: f32, cy: f32, size: f32, earned: u8) {
    for i in 0..3 {
        let x = cx + (i as f32 - 1.0) * size * 1.15;
        let on = i < earned;
        rayui::icons::star(p, x, cy, size / 2.0, if on { BRASS_LIGHT } else { alpha(PAPER, 0.18) });
    }
}

/// Kaka's speech: a little Kaka and wrapped text.
pub fn speech(text: String, mood: art::Mood, look: f32) -> Element<Msg> {
    custom(move |p, r, _| {
        let c = p.colors();
        p.rect(r.x, r.y, r.w, r.h, 14.0, c.surface);
        let face = SPEECH_FACE.min(r.h - 16.0);
        art::kaka(p, r.x + 10.0 + face / 2.0, r.y + 12.0 + face * 0.6, face, look, mood, p.time);
        let w = speech_text_width(r.w);
        let x = r.x + SPEECH_FACE + 26.0;
        let size = SPEECH_SIZE;
        let line = SPEECH_LINE;
        let lines = wrap_text(p, &text, w, size, Weight::Regular);
        let max = speech_lines().min(((r.h - 20.0) / line).floor().max(1.0) as usize);
        let mut y = r.y + 12.0;
        for (i, l) in lines.iter().enumerate().take(max) {
            let l = if i + 1 == max && lines.len() > max { p.fit(&format!("{l}…"), w, size, Weight::Regular) } else { l.clone() };
            p.text(&l, x, y, size, Weight::Regular, c.on_surface);
            y += line;
        }
    })
    .fill()
}

/// A badge: a coloured dot and a word, for a check's result.
pub fn draw_badge(p: &mut Painter, x: f32, cy: f32, ok: Option<bool>, text: &str, size: f32) -> f32 {
    let (c, mark) = match ok {
        Some(true) => (OK, "✓"),
        Some(false) => (art::BAD, "✗"),
        None => (rgb(0x8f8574), "·"),
    };
    p.circle(x + size * 0.45, cy, size * 0.45, alpha(c, 0.25));
    crate::mono::text_center(p, mark, x + size * 0.45, cy, size * 0.8, c);
    let _ = INK;
    p.text_mid(text, x + size * 1.15, cy, size, Weight::Regular, PAPER) + size * 1.15
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mono;
    impl rayui::paint::Measure for Mono {
        fn text_width(&mut self, text: &str, size: f32, _: Weight) -> f32 {
            text.chars().count() as f32 * size * 0.5
        }
    }

    #[test]
    fn cjk_closing_punctuation_never_starts_a_line() {
        let lines = wrap_text(&mut Mono, "你好世界。再见", 20.0, 10.0, Weight::Regular);
        assert_eq!(lines, ["你好世", "界。再见"]);
    }

    #[test]
    fn keywords_are_highlighted() {
        let parts = highlight("theorem t : a = b := by");
        assert_eq!(parts[0], ("theorem".into(), Style::Keyword));
        assert!(parts.iter().any(|(s, st)| s == "by" && *st == Style::Keyword));
        assert_eq!(parts.iter().map(|p| p.0.as_str()).collect::<String>(), "theorem t : a = b := by");
        let parts = highlight("-- a comment");
        assert_eq!(parts.last().unwrap().1, Style::Dim);
    }

    #[test]
    fn long_goals_keep_their_target() {
        let goal = "case pos\nP : Type\nshaves : P → P → Prop\nb : P\nh :\n  ∀ (x : P),\n    shaves b x ↔\n      ¬shaves x x\nhs : shaves b b\n⊢ False";
        let (lines, hidden) = fold_goal(goal, 5);
        assert_eq!(lines.first().unwrap(), "case pos");
        assert_eq!(lines.last().unwrap(), "⊢ False");
        assert!(lines.contains(&"hs : shaves b b".to_string()));
        assert!(lines.len() <= 5);
        assert!(hidden > 0);
        let (short, hidden) = fold_goal("b : Bool\n⊢ b = b", 5);
        assert_eq!((short.len(), hidden), (2, 0));
    }
}
