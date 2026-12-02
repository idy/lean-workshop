//! The map: the Journey, the Museum and the Workshop joined by a path, with
//! Kaka walking to the place you choose.

use crate::app::{Game, Msg};
use crate::art::{self, Mood, BRASS, BRASS_LIGHT, INK, PAPER};
use crate::content::{content, ui};
use rayui::prelude::*;
use rayui::shell::Page;

pub const WALK_SECONDS: f32 = 0.7;

/// The three places' centers, as fractions of the map.
const PLACES: [(f32, f32); 3] = [(0.19, 0.46), (0.5, 0.36), (0.81, 0.46)];

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn view(g: &Game) -> Page<Msg> {
    let lang = g.lang;
    let c = content();
    let stars = g.save.total_stars();
    let max_stars = c.journey.levels.len() as u32 * 3;
    let seen = g.save.seen.len();
    let titles = [ui(lang, "map.journey"), ui(lang, "map.museum"), ui(lang, "map.workshop")];
    let details = [
        format!("★ {stars}/{max_stars}"),
        ui(lang, "map.seen").replace("{n}", &seen.to_string()).replace("{m}", &c.museum.exhibits.len().to_string()),
        ui(lang, "map.works").replace("{n}", &g.save.projects.len().to_string()),
    ];
    let blurbs = [ui(lang, "map.journey_blurb"), ui(lang, "map.museum_blurb"), ui(lang, "map.workshop_blurb")];
    let (sel, from, moved_at) = (g.map_sel, g.map_from, g.map_moved_at);
    let map = custom(move |p, r, s| {
        let t = p.time;
        art::scenery(p, r.x, r.y, r.w, r.h, t);
        let at = |i: usize| (r.x + r.w * PLACES[i].0, r.y + r.h * PLACES[i].1);
        // The path.
        let ground = r.y + r.h * 0.74;
        let path_y = |x: f32| ground + ((x - r.x) / r.w * std::f32::consts::TAU).sin() * 10.0;
        let mut x = r.x + r.w * 0.08;
        while x < r.x + r.w * 0.92 {
            p.circle(x, path_y(x), 9.0, alpha(rgb(0xc9a877), 0.85));
            x += 13.0;
        }
        let size = (r.h * 0.34).min(r.w * 0.2);
        for i in 0..3 {
            let (cx, cy) = at(i);
            let chosen = i == sel;
            if chosen {
                p.circle_gradient(cx, cy, size * 0.95, alpha(BRASS_LIGHT, 0.35), alpha(BRASS_LIGHT, 0.0));
            }
            match i {
                0 => art::station(p, cx, cy, size, t),
                1 => art::museum(p, cx, cy, size),
                _ => art::shed(p, cx, cy, size, t),
            }
            // The sign under each place.
            let sy = ground + 34.0;
            let w = (size * 1.55).min(r.w / 3.0 - 18.0);
            let bg = if chosen { BRASS } else { alpha(INK, 0.75) };
            let fg = if chosen { INK } else { PAPER };
            p.shadow(cx - w / 2.0, sy, w, 76.0, 12.0, 6.0, 0.5);
            p.rect(cx - w / 2.0, sy, w, 76.0, 12.0, bg);
            p.text_center(titles[i], cx, sy + 25.0, 32.0, Weight::Display, fg);
            p.text_center(&details[i], cx, sy + 56.0, 22.0, Weight::Regular, alpha(fg, 0.85));
        }
        // Kaka walks along the path to the chosen place.
        let walk = ease(((t - moved_at) as f32) / WALK_SECONDS);
        let walking = walk < 1.0;
        let x0 = at(from).0;
        let x1 = at(sel).0;
        let kx = x0 + (x1 - x0) * walk + size * 0.42;
        let look = if walking { (x1 - x0).signum() } else { 0.0 };
        let mood = if walking { Mood::Walking } else { Mood::Idle };
        art::kaka(p, kx, path_y(kx) - size * 0.22, size * 0.42, look, mood, t);
        // What the chosen place is for.
        let blurb = blurbs[sel];
        let bw = p.measure(blurb, 26.0, Weight::Regular) + 40.0;
        let by = r.y + 14.0;
        p.rect(r.cx() - bw / 2.0, by, bw, 46.0, 23.0, alpha(INK, 0.6));
        p.text_center(blurb, r.cx(), by + 23.0, 26.0, Weight::Regular, PAPER);
        if s.focused {
            p.outline(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0, 16.0, 3.0, alpha(BRASS, 0.4));
        }
    })
    .fill()
    .autofocus()
    .on_adjust(Msg::MapMove)
    .on_press_hint(Msg::MapEnter, ui(lang, "map.enter"))
    .on_menu(Msg::OpenSettings, ui(lang, "map.settings"));
    page(ui(lang, "app.name")).brand().body(map).on_back_hint(Msg::Back, ui(lang, "map.quit"))
}
