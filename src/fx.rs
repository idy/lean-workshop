//! Short animations: gears when Lean accepts a step, smoke when it refuses,
//! the Q.E.D. stamp and confetti when a proof is done, and the split when
//! `cases` opens several goals.
//!
//! An effect is just its kind and start time. Every frame draws it from the
//! time since it started, with positions from a fixed hash, so nothing is
//! allocated or simulated while it plays, and once all effects have ended the
//! app stops asking for frames.

use crate::art::{self, BAD, BRASS, BRASS_LIGHT, GLOW, OK, PAPER, PLUM, SKY, TEAL};
use rayui::ffi::{self, Color, Vector2};
use rayui::geom::Rect;
use rayui::paint::Painter;
use rayui::platform::fonts::Weight;
use rayui::prelude::{alpha, mix, rgb};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Lean accepted a step.
    Gears,
    /// Lean refused.
    Smoke,
    /// A proof or level is done.
    Stamp,
    Confetti,
    /// Goals split into this many cases.
    Split(u8),
}

impl Kind {
    pub fn seconds(self) -> f64 {
        match self {
            Kind::Gears => 0.9,
            Kind::Smoke => 1.1,
            Kind::Stamp => 1.4,
            Kind::Confetti => 2.4,
            Kind::Split(_) => 0.7,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effect {
    pub kind: Kind,
    pub at: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effects {
    pub list: Vec<Effect>,
    /// Full motion: shaking and confetti. Off keeps the screen still.
    pub motion: bool,
}

/// A repeatable pseudo-random number in 0–1 for particle `i` of an effect.
pub fn hash(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9e37_79b9) ^ salt.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x & 0xffff) as f32 / 65535.0
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

impl Effects {
    pub fn add(&mut self, kind: Kind, now: f64) {
        if !self.motion && kind == Kind::Confetti {
            return;
        }
        self.list.retain(|e| now - e.at < e.kind.seconds());
        // At most a handful at once: the list stays tiny.
        if self.list.len() >= 8 {
            self.list.remove(0);
        }
        self.list.push(Effect { kind, at: now });
    }

    pub fn active(&self, now: f64) -> bool {
        self.list.iter().any(|e| now - e.at < e.kind.seconds())
    }

    fn progress(&self, kind: fn(Kind) -> bool, now: f64) -> Option<(f32, Effect)> {
        self.list.iter().rev().find(|e| kind(e.kind) && now - e.at < e.kind.seconds()).map(|e| {
            (((now - e.at) / e.kind.seconds()) as f32, *e)
        })
    }

    /// How far the machine's stage is shaken now.
    pub fn shake(&self, now: f64) -> (f32, f32) {
        if !self.motion {
            return (0.0, 0.0);
        }
        if let Some((t, _)) = self.progress(|k| k == Kind::Smoke, now) {
            let a = (1.0 - t / 0.35).max(0.0) * 7.0;
            return (((now * 70.0).sin() as f32) * a, 0.0);
        }
        if let Some((t, _)) = self.progress(|k| k == Kind::Stamp, now) {
            // The stamp lands at 35% of its time.
            let after = (t - 0.35) / 0.15;
            if (0.0..1.0).contains(&after) {
                let a = (1.0 - after) * 6.0;
                return (0.0, ((now * 60.0).sin() as f32) * a);
            }
        }
        (0.0, 0.0)
    }

    /// How strongly the split animation spreads the cases out (0 → together, 1 → apart).
    pub fn split(&self, now: f64) -> f32 {
        match self.progress(|k| matches!(k, Kind::Split(_)), now) {
            Some((t, _)) => ease_out(t),
            None => 1.0,
        }
    }

    /// Gears and smoke over a machine's stage.
    pub fn draw_stage(&self, p: &mut Painter, r: Rect, now: f64) {
        if let Some((t, e)) = self.progress(|k| k == Kind::Gears, now) {
            let fade = 1.0 - t;
            let spin = (t * 6.0) + e.at as f32;
            let y = r.y + r.h * 0.18;
            for (i, (fx, rr, teeth, dir)) in [(0.18, 26.0, 9, 1.0), (0.3, 16.0, 7, -1.6), (0.82, 22.0, 8, -1.2)].iter().enumerate() {
                let pop = ease_out((t * 3.0 - i as f32 * 0.2).clamp(0.0, 1.0));
                let c = alpha(mix(BRASS, BRASS_LIGHT, 0.3), fade);
                art::gear(p, r.x + r.w * fx, y + (1.0 - pop) * 20.0, rr * pop, *teeth, spin * dir, c);
            }
            // A puff of steam.
            for i in 0..6 {
                let a = hash(i, 7) * std::f32::consts::TAU;
                let d = t * (30.0 + hash(i, 8) * 40.0);
                p.circle(r.cx() + a.cos() * d, r.y + r.h * 0.35 - t * 50.0 + a.sin() * d * 0.4, 8.0 + t * 14.0, alpha(PAPER, 0.25 * fade));
            }
        }
        if let Some((t, _)) = self.progress(|k| k == Kind::Smoke, now) {
            for i in 0..9 {
                let delay = hash(i, 3) * 0.3;
                let tt = ((t - delay) / (1.0 - delay)).clamp(0.0, 1.0);
                if tt <= 0.0 {
                    continue;
                }
                let x = r.cx() + (hash(i, 4) - 0.5) * r.w * 0.4 + tt * (hash(i, 5) - 0.5) * 60.0;
                let y = r.y + r.h * 0.55 - tt * r.h * 0.5;
                let size = 10.0 + tt * 26.0;
                p.circle(x, y, size, alpha(rgb(0x2a2622), 0.55 * (1.0 - tt)));
            }
        }
    }

    /// The Q.E.D. stamp in `r`, landing a third of the way in.
    pub fn draw_stamp(&self, p: &mut Painter, r: Rect, now: f64, label: &str) {
        let Some((t, _)) = self.progress(|k| k == Kind::Stamp, now) else {
            stamp(p, r.cx(), r.cy(), 1.0, r.h.min(r.w) / 160.0, label);
            return;
        };
        let land = (t / 0.35).clamp(0.0, 1.0);
        let scale = if self.motion { 2.6 - 1.6 * ease_out(land) } else { 1.0 };
        let opacity = if self.motion { land.min(1.0) } else { (t * 4.0).min(1.0) };
        let before = p.opacity;
        p.opacity *= opacity;
        stamp(p, r.cx(), r.cy(), scale, r.h.min(r.w) / 160.0, label);
        p.opacity = before;
    }

    /// Confetti over the whole screen.
    pub fn draw_confetti(&self, p: &mut Painter, w: f32, h: f32, now: f64) {
        let Some((t, e)) = self.progress(|k| k == Kind::Confetti, now) else { return };
        let colors = [BRASS, BRASS_LIGHT, OK, SKY, BAD, PLUM, TEAL, GLOW];
        let secs = t * e.kind.seconds() as f32;
        let fade = (1.0 - (t - 0.75) * 4.0).clamp(0.0, 1.0);
        for i in 0..96 {
            let x0 = w * (0.2 + 0.6 * hash(i, 11));
            let vx = (hash(i, 12) - 0.5) * w * 0.9;
            let vy = -h * (0.7 + 0.6 * hash(i, 13));
            let g = h * 1.6;
            let x = x0 + vx * secs * 0.8;
            let y = h * 0.55 + vy * secs + 0.5 * g * secs * secs;
            if y > h + 20.0 {
                continue;
            }
            let spin = secs * (4.0 + hash(i, 14) * 8.0) * 57.0;
            let c = alpha(colors[(i as usize) % colors.len()], fade);
            p.rect_rot(x, y, 10.0, 5.0 + 4.0 * (spin.to_radians()).sin().abs(), spin, c);
        }
    }
}

/// Text centered on `(cx, cy)` scaled from a fixed `base_size` atlas so a zoom
/// animation never rasterizes a fresh CJK font atlas per frame.
#[allow(clippy::too_many_arguments)]
fn text_center_scaled(p: &mut Painter, text: &str, cx: f32, cy: f32, base_size: f32, scale: f32, weight: Weight, c: Color) {
    let c = if p.opacity >= 1.0 { c } else { alpha(c, p.opacity) };
    if text.is_empty() || c.a == 0 || scale <= 0.0 {
        return;
    }
    let draw_size = base_size * scale;
    let w = p.measure(text, base_size, weight) * scale;
    let x = cx - w / 2.0 + p.origin.0;
    let y = cy - draw_size * p.fonts.midline(weight) + p.origin.1;
    let px_size = (base_size * p.scale * p.dpi).round() as u32;
    let font = p.fonts.face(weight, px_size);
    let cs = if text.as_bytes().contains(&0) {
        std::ffi::CString::new(text.bytes().filter(|&b| b != 0).collect::<Vec<_>>()).unwrap_or_default()
    } else {
        std::ffi::CString::new(text).unwrap_or_default()
    };
    let s = p.scale;
    unsafe {
        let px = (x * s * p.dpi).round() / p.dpi;
        let py = (y * s * p.dpi).round() / p.dpi;
        ffi::DrawTextEx(font, cs.as_ptr(), Vector2 { x: px, y: py }, draw_size * s, 0.0, c);
    }
}

/// The round Q.E.D. stamp.
pub fn stamp(p: &mut Painter, cx: f32, cy: f32, scale: f32, unit: f32, label: &str) {
    let r = 62.0 * unit * scale;
    let red = rgb(0xd9483b);
    p.ring(cx, cy, r - 6.0 * unit * scale, r, 0.0, 360.0, red);
    p.ring(cx, cy, r - 14.0 * unit * scale, r - 11.0 * unit * scale, 0.0, 360.0, red);
    p.rect_rot(cx, cy, r * 2.1, r * 0.62, -12.0, red);
    text_center_scaled(p, label, cx, cy - 1.0 * unit, 34.0 * unit, scale, Weight::Display, PAPER);
    let _ = GLOW;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_end_and_the_list_stays_small() {
        let mut fx = Effects { list: Vec::new(), motion: true };
        for i in 0..20 {
            fx.add(Kind::Gears, i as f64 * 0.01);
        }
        assert!(fx.list.len() <= 8);
        assert!(fx.active(0.5));
        assert!(!fx.active(10.0));
        assert_eq!(fx.shake(10.0), (0.0, 0.0));
    }

    #[test]
    fn reduced_motion_keeps_the_screen_still() {
        let mut fx = Effects { list: Vec::new(), motion: false };
        fx.add(Kind::Smoke, 0.0);
        fx.add(Kind::Confetti, 0.0);
        assert_eq!(fx.shake(0.1), (0.0, 0.0));
        assert!(fx.list.iter().all(|e| e.kind != Kind::Confetti));
    }

    #[test]
    fn hashes_spread_over_the_unit_interval() {
        let v: Vec<f32> = (0..1000).map(|i| hash(i, 1)).collect();
        assert!(v.iter().all(|x| (0.0..=1.0).contains(x)));
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        assert!((mean - 0.5).abs() < 0.05, "{mean}");
    }
}
