//! The Store's icon and cover, drawn with the game's own art so they match it.

use crate::app::Msg;
use crate::art::{self, Mood, BRASS, BRASS_DARK, BRASS_LIGHT, INK, PAPER};
use rayui::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Icon,
    Cover,
}

pub fn view(piece: Piece) -> Element<Msg> {
    custom(move |p, r, _| {
        // A fixed time, so captures are the same every run.
        let t = 1.3;
        match piece {
            Piece::Icon => icon(p, r, t),
            Piece::Cover => cover(p, r, t),
        }
    })
    .fill()
}

fn icon(p: &mut Painter, r: rayui::geom::Rect, t: f64) {
    p.gradient_v(r.x, r.y, r.w, r.h, rgb(0x3a2c1c), rgb(0x18130d));
    let s = r.w.min(r.h);
    let (cx, cy) = (r.cx(), r.cy());
    p.circle_gradient(cx, cy - s * 0.05, s * 0.5, alpha(BRASS, 0.45), alpha(BRASS, 0.0));
    art::gear(p, cx + s * 0.26, cy - s * 0.24, s * 0.17, 10, 0.2, BRASS_DARK);
    art::gear(p, cx - s * 0.3, cy - s * 0.2, s * 0.1, 8, 0.5, alpha(BRASS_DARK, 0.8));
    art::kaka(p, cx, cy + s * 0.06, s * 0.62, 0.3, Mood::Happy, 0.0);
    // The turnstile ⊢ on Kaka's chest plate.
    crate::mono::text_center(p, "⊢", cx, cy + s * 0.2, s * 0.13, BRASS_LIGHT);
    let _ = t;
}

fn cover(p: &mut Painter, r: rayui::geom::Rect, t: f64) {
    art::scenery(p, r.x, r.y, r.w, r.h, t);
    let size = r.h * 0.3;
    let ground = r.y + r.h * 0.7;
    let mut x = r.x + r.w * 0.06;
    while x < r.x + r.w * 0.94 {
        p.circle(x, ground + ((x / r.w) * std::f32::consts::TAU).sin() * 10.0, 10.0, alpha(rgb(0xc9a877), 0.85));
        x += 15.0;
    }
    art::station(p, r.x + r.w * 0.17, r.y + r.h * 0.55, size, t);
    art::museum(p, r.x + r.w * 0.5, r.y + r.h * 0.52, size);
    art::shed(p, r.x + r.w * 0.83, r.y + r.h * 0.55, size, t);
    art::kaka(p, r.x + r.w * 0.36, ground - size * 0.2, size * 0.55, 0.4, Mood::Happy, 0.0);
    // The title on a brass plate.
    let title = "Lean Workshop · 机关工坊";
    let fs = r.h * 0.085;
    let w = p.measure(title, fs, Weight::Display) + fs * 1.4;
    let (tx, ty) = (r.cx() - w / 2.0, r.y + r.h * 0.07);
    p.shadow(tx, ty, w, fs * 1.7, fs * 0.4, 12.0, 0.8);
    p.rect(tx, ty, w, fs * 1.7, fs * 0.4, BRASS);
    p.rect(tx + 6.0, ty + 6.0, w - 12.0, fs * 1.7 - 12.0, fs * 0.35, alpha(BRASS_LIGHT, 0.25));
    p.text_center(title, r.cx(), ty + fs * 0.85, fs, Weight::Display, INK);
    let _ = PAPER;
}
