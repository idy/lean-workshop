//! Everything the game draws itself: the mascot Kaka, the machines, gears,
//! the map and the museum's illustrations. All shapes, no textures, in
//! logical units, so they stay sharp on any screen.

use rayui::ffi::Color;
use rayui::paint::Painter;
use rayui::platform::fonts::Weight;
use rayui::prelude::{alpha, mix, rgb};
use std::f32::consts::TAU;

pub const BRASS: Color = rgb(0xeaa645);
pub const BRASS_DARK: Color = rgb(0xa8721f);
pub const BRASS_LIGHT: Color = rgb(0xffd98a);
pub const STEEL: Color = rgb(0x6f6a62);
pub const STEEL_DARK: Color = rgb(0x3d3933);
pub const INK: Color = rgb(0x17140f);
pub const PAPER: Color = rgb(0xf3eadc);
pub const GLOW: Color = rgb(0xffcf45);
pub const OFF: Color = rgb(0x4a433a);
pub const OK: Color = rgb(0x6bcb94);
pub const BAD: Color = rgb(0xf2836d);
pub const SKY: Color = rgb(0x6fa3c7);
pub const PLUM: Color = rgb(0x8d5bc9);
pub const TEAL: Color = rgb(0x48b3a8);

/// A gear: `teeth` teeth around a disc of radius `r`, turned by `angle` radians.
pub fn gear(p: &Painter, cx: f32, cy: f32, r: f32, teeth: u32, angle: f32, c: Color) {
    let tooth = r * 0.34;
    for i in 0..teeth {
        let a = angle + i as f32 * TAU / teeth as f32;
        let (x, y) = (cx + a.cos() * (r + tooth * 0.3), cy + a.sin() * (r + tooth * 0.3));
        p.rect_rot(x, y, tooth * 1.1, tooth * 0.9, a.to_degrees(), c);
    }
    p.circle(cx, cy, r, c);
    p.circle(cx, cy, r * 0.62, mix(c, INK, 0.25));
    p.circle(cx, cy, r * 0.22, INK);
}

/// Kaka's mood.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mood {
    Idle,
    Happy,
    Worried,
    Walking,
}

/// Kaka, the workshop's little robot: centered on (cx, cy), `s` units tall.
/// `look` (-1 to 1) turns the eyes; `t` is the time in seconds.
pub fn kaka(p: &mut Painter, cx: f32, cy: f32, s: f32, look: f32, mood: Mood, t: f64) {
    let u = s / 100.0;
    let hop = match mood {
        Mood::Happy => -((t * 7.0).sin().abs() as f32) * 14.0 * u,
        Mood::Walking => -((t * 12.0).sin().abs() as f32) * 5.0 * u,
        _ => ((t * 2.0).sin() as f32) * 1.2 * u,
    };
    let cy = cy + hop;
    // Shadow on the ground.
    p.rect(cx - 32.0 * u, cy + 48.0 * u - hop, 64.0 * u, 8.0 * u, 4.0 * u, alpha(INK, 0.35));
    // Wheels.
    for dx in [-22.0, 22.0] {
        p.circle(cx + dx * u, cy + 42.0 * u, 9.0 * u, STEEL_DARK);
        p.circle(cx + dx * u, cy + 42.0 * u, 4.0 * u, STEEL);
    }
    // Antenna, with a light that glows when Kaka is happy.
    p.line(cx, cy - 38.0 * u, cx + 4.0 * u, cy - 56.0 * u, 3.0 * u, STEEL_DARK);
    let bulb = if mood == Mood::Happy { GLOW } else { mix(BAD, BRASS, 0.5 + 0.5 * (t * 3.0).sin() as f32) };
    p.circle(cx + 4.0 * u, cy - 58.0 * u, 9.0 * u, alpha(bulb, 0.25));
    p.circle(cx + 4.0 * u, cy - 58.0 * u, 5.0 * u, bulb);
    // Body and head.
    p.rect(cx - 30.0 * u, cy + 8.0 * u, 60.0 * u, 34.0 * u, 10.0 * u, BRASS_DARK);
    p.rect(cx - 40.0 * u, cy - 40.0 * u, 80.0 * u, 54.0 * u, 18.0 * u, BRASS);
    p.rect(cx - 36.0 * u, cy - 37.0 * u, 72.0 * u, 10.0 * u, 6.0 * u, alpha(BRASS_LIGHT, 0.55));
    // Bolts.
    for dx in [-33.0, 33.0] {
        p.circle(cx + dx * u, cy - 13.0 * u, 3.0 * u, BRASS_DARK);
    }
    // Face screen.
    p.rect(cx - 28.0 * u, cy - 28.0 * u, 56.0 * u, 34.0 * u, 10.0 * u, INK);
    let ex = look.clamp(-1.0, 1.0) * 6.0 * u;
    // A blink every few seconds.
    let blink = ((t % 3.7) < 0.14) as u8 as f32;
    let eye_c = if mood == Mood::Worried { mix(PAPER, SKY, 0.4) } else { rgb(0x9ef0ff) };
    for dx in [-12.0, 12.0] {
        let x = cx + dx * u + ex;
        match mood {
            Mood::Happy => {
                p.ring(x, cy - 8.0 * u, 5.0 * u, 8.0 * u, 200.0, 340.0, eye_c);
            }
            _ => {
                let h = (14.0 * (1.0 - blink) + 2.0 * blink) * u;
                p.rect(x - 4.0 * u, cy - 11.0 * u - h / 2.0 + 2.0 * u, 8.0 * u, h, 4.0 * u, eye_c);
            }
        }
    }
    if mood == Mood::Worried {
        let drop = (t * 1.5 % 1.0) as f32;
        p.circle(cx + 44.0 * u, cy - 26.0 * u + drop * 10.0 * u, 4.0 * u, alpha(SKY, 1.0 - drop));
    }
    // Cheeks.
    for dx in [-22.0, 22.0] {
        p.circle(cx + dx * u + ex, cy + 0.0 * u, 3.5 * u, alpha(BAD, 0.6));
    }
}

/// A lamp: on, off, or under its hood (`None`), with an optional label.
pub fn lamp(p: &mut Painter, cx: f32, cy: f32, s: f32, on: Option<bool>, t: f64) {
    let u = s / 100.0;
    let lit = on == Some(true);
    if lit {
        let pulse = 0.85 + 0.15 * (t * 4.0).sin() as f32;
        p.circle_gradient(cx, cy - 10.0 * u, 70.0 * u * pulse, alpha(GLOW, 0.55), alpha(GLOW, 0.0));
    }
    p.circle(cx, cy - 10.0 * u, 34.0 * u, if lit { GLOW } else { OFF });
    let fil = if lit { rgb(0xc97a0c) } else { STEEL };
    p.line(cx - 12.0 * u, cy - 4.0 * u, cx - 6.0 * u, cy - 18.0 * u, 2.5 * u, fil);
    p.line(cx - 6.0 * u, cy - 18.0 * u, cx, cy - 4.0 * u, 2.5 * u, fil);
    p.line(cx, cy - 4.0 * u, cx + 6.0 * u, cy - 18.0 * u, 2.5 * u, fil);
    p.line(cx + 6.0 * u, cy - 18.0 * u, cx + 12.0 * u, cy - 4.0 * u, 2.5 * u, fil);
    p.rect(cx - 15.0 * u, cy + 20.0 * u, 30.0 * u, 10.0 * u, 2.0 * u, BRASS);
    p.rect(cx - 13.0 * u, cy + 30.0 * u, 26.0 * u, 20.0 * u, 4.0 * u, STEEL);
    if on.is_none() {
        // The hood.
        p.rect(cx - 46.0 * u, cy - 52.0 * u, 92.0 * u, 104.0 * u, 46.0 * u, rgb(0x6e6252));
        p.rect(cx - 50.0 * u, cy + 44.0 * u, 100.0 * u, 12.0 * u, 4.0 * u, rgb(0x5a4f42));
        p.text_center("?", cx, cy - 2.0 * u, 48.0 * u, Weight::Display, PAPER);
    }
}

/// The railway switch, pointing left or right, or jammed.
pub fn track(p: &mut Painter, cx: f32, cy: f32, s: f32, right: bool, jam: bool, t: f64) {
    let u = s / 100.0;
    let (bx, by) = (cx, cy + 50.0 * u);
    let pivot = (cx, cy + 10.0 * u);
    let left_end = (cx - 50.0 * u, cy - 50.0 * u);
    let right_end = (cx + 50.0 * u, cy - 50.0 * u);
    let rail = |p: &Painter, a: (f32, f32), b: (f32, f32), on: bool| {
        p.line(a.0, a.1, b.0, b.1, 9.0 * u, if on { BRASS } else { OFF });
    };
    rail(p, pivot, left_end, !right && !jam);
    rail(p, pivot, right_end, right && !jam);
    rail(p, (bx, by), pivot, true);
    let wobble = if jam { ((t * 40.0).sin() as f32) * 3.0 * u } else { 0.0 };
    p.circle(pivot.0 + wobble, pivot.1, 8.0 * u, PAPER);
    p.circle(pivot.0 + wobble, pivot.1, 4.0 * u, INK);
    for (end, label) in [(left_end, "L"), (right_end, "R")] {
        let on = (label == "R") == right && !jam;
        p.circle(end.0, end.1 - 12.0 * u, 13.0 * u, if on { BRASS } else { STEEL_DARK });
        p.text_center(label, end.0, end.1 - 12.0 * u, 16.0 * u, Weight::Bold, if on { INK } else { PAPER });
    }
}

/// The double gate: two switches and a gate that opens.
pub fn gate(p: &mut Painter, cx: f32, cy: f32, s: f32, a: bool, b: bool, open: Option<bool>) {
    let u = s / 100.0;
    let open_f = match open {
        Some(true) => 1.0,
        _ => 0.0,
    };
    // Posts and doors.
    p.rect(cx - 56.0 * u, cy - 40.0 * u, 10.0 * u, 70.0 * u, 2.0 * u, STEEL_DARK);
    p.rect(cx + 46.0 * u, cy - 40.0 * u, 10.0 * u, 70.0 * u, 2.0 * u, STEEL_DARK);
    let door_w = 46.0 * u * (1.0 - 0.75 * open_f);
    let door_c = match open {
        Some(true) => OK,
        Some(false) => mix(BAD, STEEL, 0.4),
        None => STEEL,
    };
    p.rect(cx - 46.0 * u, cy - 34.0 * u, door_w, 60.0 * u, 3.0 * u, door_c);
    p.rect(cx + 46.0 * u - door_w, cy - 34.0 * u, door_w, 60.0 * u, 3.0 * u, door_c);
    for i in 0..3 {
        let y = cy - 24.0 * u + i as f32 * 18.0 * u;
        p.line(cx - 46.0 * u, y, cx - 46.0 * u + door_w, y, 2.0 * u, alpha(INK, 0.4));
        p.line(cx + 46.0 * u - door_w, y, cx + 46.0 * u, y, 2.0 * u, alpha(INK, 0.4));
    }
    // Switches.
    for (dx, on) in [(-30.0, a), (30.0, b)] {
        let x = cx + dx * u;
        let y = cy + 50.0 * u;
        p.rect(x - 12.0 * u, y - 8.0 * u, 24.0 * u, 20.0 * u, 4.0 * u, STEEL_DARK);
        let tip = if on { (x + 10.0 * u, y - 16.0 * u) } else { (x - 10.0 * u, y - 16.0 * u) };
        p.line(x, y, tip.0, tip.1, 4.0 * u, PAPER);
        p.circle(tip.0, tip.1, 5.0 * u, if on { GLOW } else { OFF });
    }
}

/// The gremlin: a mischievous purple blob that runs off with a disproved claim.
pub fn gremlin(p: &mut Painter, cx: f32, cy: f32, s: f32, beaten: f32, t: f64) {
    let u = s / 100.0;
    let run = beaten.clamp(0.0, 1.0);
    let cx = cx + run * run * 120.0 * u;
    let bob = ((t * if run > 0.0 { 16.0 } else { 3.0 }).sin() as f32) * 3.0 * u;
    let cy = cy + bob;
    for dx in [-14.0, 14.0] {
        p.triangle((cx + dx * u - 6.0 * u, cy - 30.0 * u), (cx + dx * u + 6.0 * u, cy - 30.0 * u), (cx + dx * 1.4 * u, cy - 48.0 * u), PLUM);
    }
    p.circle(cx, cy, 34.0 * u, PLUM);
    p.circle(cx, cy + 8.0 * u, 26.0 * u, mix(PLUM, PAPER, 0.2));
    for dx in [-11.0, 11.0] {
        p.circle(cx + dx * u, cy - 6.0 * u, 8.0 * u, PAPER);
        p.circle(cx + dx * u + 2.0 * u, cy - 5.0 * u, 3.5 * u, INK);
    }
    if run > 0.0 {
        p.ring(cx, cy + 12.0 * u, 6.0 * u, 9.0 * u, 200.0, 340.0, INK);
    } else {
        p.ring(cx, cy + 6.0 * u, 7.0 * u, 10.0 * u, 20.0, 160.0, INK);
    }
    // The claim's sign.
    let sx = cx - 64.0 * u;
    p.line(sx + 30.0 * u, cy + 10.0 * u, sx + 52.0 * u, cy + 4.0 * u, 3.0 * u, PLUM);
    p.rect(sx - 12.0 * u, cy - 4.0 * u, 50.0 * u, 34.0 * u, 4.0 * u, PAPER);
    let mark = if run > 0.0 { "✗" } else { "∀" };
    p.text_center(mark, sx + 13.0 * u, cy + 13.0 * u, 24.0 * u, Weight::Mono, if run > 0.0 { BAD } else { INK });
}

/// Compass directions in Lean's order: north, east, south, west.
pub const DIRS: [&str; 4] = ["north", "east", "south", "west"];

pub fn dir_index(name: &str) -> Option<usize> {
    let name = name.trim_start_matches('.').trim_start_matches("Dir.");
    DIRS.iter().position(|d| *d == name)
}

/// The robot seen from above on its compass: `facing` in quarter turns from north
/// (fractional while turning), or None when nobody knows.
pub fn robot(p: &mut Painter, cx: f32, cy: f32, s: f32, facing: Option<f32>, labels: [&str; 4], t: f64) {
    let u = s / 100.0;
    let r = 48.0 * u;
    p.circle(cx, cy, r + 4.0 * u, alpha(INK, 0.5));
    p.ring(cx, cy, r, r + 3.0 * u, 0.0, 360.0, STEEL);
    let active = facing.map(|f| (f.round() as i32).rem_euclid(4) as usize);
    for (i, label) in labels.iter().enumerate() {
        let a = i as f32 * TAU / 4.0 - TAU / 4.0;
        let (x, y) = (cx + a.cos() * (r + 16.0 * u), cy + a.sin() * (r + 16.0 * u));
        let c = if active == Some(i) { BRASS } else { rgb(0xbfb19c) };
        p.text_center(label, x, y, 17.0 * u, Weight::Bold, c);
    }
    p.circle(cx, cy, 26.0 * u, BRASS);
    p.circle(cx, cy, 20.0 * u, INK);
    match facing {
        Some(f) => {
            let a = f * TAU / 4.0 - TAU / 4.0;
            let tip = (cx + a.cos() * 34.0 * u, cy + a.sin() * 34.0 * u);
            let back = (cx - a.cos() * 10.0 * u, cy - a.sin() * 10.0 * u);
            let side = (a.sin() * 10.0 * u, -a.cos() * 10.0 * u);
            p.triangle(tip, (back.0 + side.0, back.1 + side.1), (back.0 - side.0, back.1 - side.1), BRASS_LIGHT);
            p.circle(cx, cy, 5.0 * u, BRASS);
        }
        None => {
            let spin = (t * 2.0) as f32;
            for i in 0..3 {
                let a = spin + i as f32 * TAU / 3.0;
                p.circle(cx + a.cos() * 10.0 * u, cy + a.sin() * 10.0 * u, 3.0 * u, alpha(BRASS_LIGHT, 0.5 + 0.2 * i as f32));
            }
            p.text_center("?", cx, cy, 22.0 * u, Weight::Display, PAPER);
        }
    }
}

/// A row of dominoes for induction: the first `fallen` have toppled; the next one
/// is falling with progress `falling` (0–1).
pub fn dominoes(p: &mut Painter, x: f32, y: f32, w: f32, h: f32, fallen: f32, labels: bool) {
    let n = 7;
    let gap = w / (n as f32 + 0.6);
    let dh = h * 0.62;
    let dw = gap * 0.32;
    let base = y + h * 0.86;
    p.rect(x, base, w, 4.0, 2.0, STEEL_DARK);
    for i in 0..n {
        let fx = x + gap * (i as f32 + 0.8);
        let f = (fallen - i as f32).clamp(0.0, 1.0);
        let deg = f * 62.0;
        let rad = deg.to_radians();
        let (cx, cy) = (fx + (dh / 2.0) * rad.sin(), base - (dh / 2.0) * rad.cos());
        let c = if f >= 1.0 { BRASS } else if f > 0.0 { BRASS_LIGHT } else { PAPER };
        p.rect_rot(cx, cy, dw, dh, deg, c);
        if labels {
            let label = if i == n - 1 { "…".to_string() } else { i.to_string() };
            p.text_center(&label, fx, base + 18.0, 18.0, Weight::Mono, rgb(0xbfb19c));
        }
    }
}

/// Gauss's staircases: a staircase of `n` steps and its copy turned over, sliding
/// together (`join`, 0–1) into an n × (n + 1) rectangle.
pub fn staircases(p: &mut Painter, x: f32, y: f32, w: f32, h: f32, n: usize, join: f32) {
    let cell = (w / (n as f32 + 2.5)).min(h / (n as f32 + 1.5));
    let ox = x + (w - cell * (n as f32 + 1.0)) / 2.0;
    let oy = y + (h - cell * n as f32) / 2.0;
    let slide = (1.0 - join.clamp(0.0, 1.0)) * cell * 1.2;
    for row in 0..n {
        // Row `row` of the first staircase has row + 1 blocks, from the left.
        for col in 0..=row {
            let bx = ox + col as f32 * cell - slide;
            p.rect(bx + 1.5, oy + row as f32 * cell + 1.5, cell - 3.0, cell - 3.0, 3.0, BRASS);
        }
        // The copy, turned over: n - row blocks from the right.
        for k in 0..(n - row) {
            let col = n - k;
            let bx = ox + col as f32 * cell + slide;
            p.rect(bx + 1.5, oy + row as f32 * cell + 1.5, cell - 3.0, cell - 3.0, 3.0, TEAL);
        }
    }
    if join >= 1.0 {
        p.outline(ox - 3.0, oy - 3.0, cell * (n as f32 + 1.0) + 6.0, cell * n as f32 + 6.0, 6.0, 3.0, PAPER);
    }
}

/// The barber's dilemma: two paths from the question, both ending in a crash.
pub fn barber(p: &mut Painter, x: f32, y: f32, w: f32, h: f32, step: usize, t: f64) {
    let cx = x + w / 2.0;
    let u = (w.min(h * 1.1)) / 300.0;
    // The barber.
    let by = y + h * 0.26;
    p.circle(cx, by, 26.0 * u, rgb(0xe9c39b));
    p.rect(cx - 26.0 * u, by - 30.0 * u, 52.0 * u, 14.0 * u, 7.0 * u, INK);
    p.rect(cx - 30.0 * u, by + 26.0 * u, 60.0 * u, 54.0 * u, 14.0 * u, PAPER);
    p.line(cx - 6.0 * u, by + 30.0 * u, cx + 6.0 * u, by + 60.0 * u, 3.0 * u, BAD);
    for dx in [-9.0, 9.0] {
        p.circle(cx + dx * u, by - 2.0 * u, 3.0 * u, INK);
    }
    // Scissors.
    let snip = ((t * 6.0).sin() as f32) * 12.0;
    let sx = cx + 46.0 * u;
    p.rect_rot(sx, by + 30.0 * u, 30.0 * u, 5.0 * u, 30.0 + snip, STEEL);
    p.rect_rot(sx, by + 30.0 * u, 30.0 * u, 5.0 * u, -30.0 - snip, STEEL);
    if step >= 2 {
        p.text_center("?", cx, by - 52.0 * u, 34.0 * u, Weight::Display, BRASS_LIGHT);
    }
    // Two branches: shaves himself / doesn't.
    if step >= 3 {
        let ly = y + h * 0.78;
        for (i, dx) in [-1.0f32, 1.0].iter().enumerate() {
            let ex = cx + dx * w * 0.28;
            p.line(cx, by + 84.0 * u, ex, ly - 26.0 * u, 3.0 * u, STEEL);
            let done = step >= 4 + i;
            let c = if done { BAD } else { STEEL_DARK };
            p.circle(ex, ly, 26.0 * u, c);
            let mark = if done { "✗" } else if i == 0 { "✓" } else { "✗" };
            let label = if done { "⊥" } else { mark };
            p.text_center(label, ex, ly, 28.0 * u, Weight::Mono, PAPER);
        }
    }
}

/// The map's scenery behind the three places.
pub fn scenery(p: &mut Painter, x: f32, y: f32, w: f32, h: f32, t: f64) {
    p.gradient_v(x, y, w, h * 0.7, rgb(0x2b3e57), rgb(0x8a6a4a));
    p.gradient_v(x, y + h * 0.7, w, h * 0.3, rgb(0x4a5a34), rgb(0x2d3720));
    // A low sun.
    p.circle_gradient(x + w * 0.82, y + h * 0.22, h * 0.32, alpha(GLOW, 0.45), alpha(GLOW, 0.0));
    p.circle(x + w * 0.82, y + h * 0.22, h * 0.06, rgb(0xffe6a3));
    // Drifting clouds.
    for (i, (cy, sp)) in [(0.12, 6.0), (0.25, 4.0)].iter().enumerate() {
        let span = w + 200.0;
        let cx = x - 100.0 + ((t as f32 * sp + i as f32 * 400.0) % span);
        let cy = y + h * cy;
        for (dx, r) in [(-30.0, 18.0), (0.0, 26.0), (30.0, 18.0)] {
            p.circle(cx + dx, cy, r, alpha(PAPER, 0.18));
        }
    }
    // Hills.
    for (i, (fx, r, c)) in [(0.1, 0.55, rgb(0x41502f)), (0.5, 0.7, rgb(0x4b5d35)), (0.92, 0.6, rgb(0x3d4b2c))].iter().enumerate() {
        let _ = i;
        p.circle(x + w * fx, y + h * 0.78 + h * r * 0.7, h * r, *c);
    }
}

/// The Journey's station: a platform, a signal and a little train.
pub fn station(p: &mut Painter, cx: f32, cy: f32, s: f32, t: f64) {
    let u = s / 100.0;
    p.rect(cx - 60.0 * u, cy + 26.0 * u, 120.0 * u, 8.0 * u, 2.0 * u, STEEL_DARK);
    for i in 0..7 {
        p.rect(cx - 58.0 * u + i as f32 * 18.0 * u, cy + 32.0 * u, 8.0 * u, 6.0 * u, 1.0, rgb(0x5a4632));
    }
    let roll = ((t * 0.8).sin() as f32) * 6.0 * u;
    let tx = cx - 10.0 * u + roll;
    p.rect(tx - 34.0 * u, cy - 10.0 * u, 58.0 * u, 34.0 * u, 8.0 * u, BAD);
    p.rect(tx + 14.0 * u, cy - 26.0 * u, 24.0 * u, 50.0 * u, 6.0 * u, mix(BAD, INK, 0.25));
    p.rect(tx - 26.0 * u, cy - 2.0 * u, 16.0 * u, 12.0 * u, 3.0 * u, rgb(0x9ef0ff));
    p.rect(tx - 6.0 * u, cy - 2.0 * u, 16.0 * u, 12.0 * u, 3.0 * u, rgb(0x9ef0ff));
    p.rect(tx - 24.0 * u, cy - 22.0 * u, 8.0 * u, 14.0 * u, 2.0, STEEL_DARK);
    let puff = (t * 1.3 % 1.0) as f32;
    p.circle(tx - 20.0 * u, cy - 30.0 * u - puff * 24.0 * u, (6.0 + puff * 8.0) * u, alpha(PAPER, 0.5 * (1.0 - puff)));
    for dx in [-22.0, 0.0, 26.0] {
        p.circle(tx + dx * u, cy + 24.0 * u, 6.0 * u, INK);
    }
    // Signal post.
    p.rect(cx + 46.0 * u, cy - 40.0 * u, 5.0 * u, 66.0 * u, 1.0, STEEL_DARK);
    p.rect(cx + 40.0 * u, cy - 50.0 * u, 18.0 * u, 26.0 * u, 4.0 * u, INK);
    p.circle(cx + 49.0 * u, cy - 43.0 * u, 4.0 * u, OK);
}

/// The Museum: columns under a pediment, with a framed theorem.
pub fn museum(p: &mut Painter, cx: f32, cy: f32, s: f32) {
    let u = s / 100.0;
    p.triangle((cx - 64.0 * u, cy - 30.0 * u), (cx + 64.0 * u, cy - 30.0 * u), (cx, cy - 62.0 * u), PAPER);
    p.triangle((cx - 48.0 * u, cy - 34.0 * u), (cx + 48.0 * u, cy - 34.0 * u), (cx, cy - 54.0 * u), rgb(0xd9ccb6));
    p.text_center("∀", cx, cy - 42.0 * u, 16.0 * u, Weight::Mono, INK);
    p.rect(cx - 64.0 * u, cy - 30.0 * u, 128.0 * u, 8.0 * u, 1.0, PAPER);
    for i in 0..5 {
        let x = cx - 52.0 * u + i as f32 * 26.0 * u;
        p.rect(x - 5.0 * u, cy - 22.0 * u, 10.0 * u, 52.0 * u, 2.0, rgb(0xe8dcc6));
    }
    p.rect(cx - 70.0 * u, cy + 30.0 * u, 140.0 * u, 8.0 * u, 1.0, PAPER);
    p.rect(cx - 76.0 * u, cy + 38.0 * u, 152.0 * u, 6.0 * u, 1.0, rgb(0xd9ccb6));
}

/// The Workshop: a shed with a big turning gear.
pub fn shed(p: &mut Painter, cx: f32, cy: f32, s: f32, t: f64) {
    let u = s / 100.0;
    p.rect(cx - 56.0 * u, cy - 24.0 * u, 112.0 * u, 66.0 * u, 4.0 * u, rgb(0x7a5136));
    p.triangle((cx - 66.0 * u, cy - 22.0 * u), (cx + 66.0 * u, cy - 22.0 * u), (cx, cy - 64.0 * u), rgb(0x5b3b28));
    p.rect(cx - 16.0 * u, cy + 4.0 * u, 32.0 * u, 38.0 * u, 3.0 * u, INK);
    p.rect(cx - 46.0 * u, cy - 8.0 * u, 20.0 * u, 18.0 * u, 2.0 * u, rgb(0xffd98a));
    gear(p, cx + 40.0 * u, cy - 44.0 * u, 18.0 * u, 9, (t * 0.9) as f32, BRASS);
    gear(p, cx + 66.0 * u, cy - 28.0 * u, 11.0 * u, 7, -(t * 1.45) as f32, BRASS_DARK);
}
