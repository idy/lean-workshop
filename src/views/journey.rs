//! The Journey: a tab per station, a tile per level, and the lemma backpack.

use super::common::{self, draw_stars, Line, MONO, MONO_LINE};
use crate::app::{Game, Msg};
use crate::art::{self, BRASS, BRASS_LIGHT, INK, PAPER, TEAL};
use crate::content::{content, ui, Kind, Lang, Level, Machine};
use rayui::prelude::*;
use rayui::shell::Page;

pub fn kind_label(lang: Lang, kind: Kind) -> &'static str {
    ui(
        lang,
        match kind {
            Kind::Rules => "kind.rules",
            Kind::Fill => "kind.fill",
            Kind::Counter => "kind.counter",
            Kind::Proof => "kind.proof",
        },
    )
}

/// A small picture of a level's machine.
pub fn draw_machine_icon(p: &mut Painter, machine: Machine, cx: f32, cy: f32, s: f32, t: f64) {
    match machine {
        Machine::Lamp => art::lamp(p, cx, cy, s, Some(true), t),
        Machine::Track => art::track(p, cx, cy, s * 0.9, true, false, t),
        Machine::Gate => art::gate(p, cx, cy, s * 0.9, true, true, Some(true)),
        Machine::Gremlin => art::gremlin(p, cx + s * 0.15, cy, s * 0.8, 0.0, t),
        Machine::Robot => art::robot(p, cx, cy, s * 0.75, Some(1.0), ["", "", "", ""], t),
    }
}

fn tile(g: &Game, index: usize, level: &'static Level) -> Element<Msg> {
    let lang = g.lang;
    let unlocked = g.unlocked(index);
    let stars = g.save.stars(&level.id);
    let number = content().levels_of(&level.station).position(|l| l.id == level.id).unwrap_or(0) + 1;
    let title = level.title.get(lang).to_string();
    let kind = kind_label(lang, level.kind);
    custom(move |p, r, s| {
        let c = p.colors();
        if s.focused {
            p.focus_ring(r.x, r.y, r.w, r.h, 16.0, s.pop);
        }
        p.shadow(r.x, r.y, r.w, r.h, 16.0, 6.0, 0.5);
        p.rect(r.x, r.y, r.w, r.h, 16.0, if s.focused { c.surface_variant } else { c.surface });
        let opacity = p.opacity;
        if !unlocked {
            p.opacity *= 0.4;
        }
        // The number, or a crown for a boss.
        let (bx, by) = (r.x + 34.0, r.y + 34.0);
        p.circle(bx, by, 22.0, if level.boss { art::BAD } else { BRASS });
        let badge = if level.boss { "♛".to_string() } else { number.to_string() };
        p.text_center(&badge, bx, by, 26.0, Weight::Display, INK);
        p.text_mid(kind, r.x + 66.0, by, 22.0, Weight::Bold, c.on_surface_variant);
        let icon = (r.h * 0.42).min(r.w * 0.3);
        draw_machine_icon(p, level.machine, r.right() - icon * 0.62, r.y + icon * 0.72, icon, p.time);
        let tw = r.w - 32.0;
        let title = p.fit(&title, tw, 32.0, Weight::Display);
        p.text(&title, r.x + 16.0, r.bottom() - 92.0, 32.0, Weight::Display, c.on_surface);
        draw_stars(p, r.x + 16.0 + 30.0, r.bottom() - 30.0, 30.0, stars);
        p.opacity = opacity;
        if !unlocked {
            rayui::icons::lock(p, r.cx(), r.cy() - 6.0, 44.0, PAPER);
        }
    })
    .fill_width()
    .height(Size::Fixed(196.0))
    .on_press_hint(Msg::OpenLevel(index), ui(lang, "journey.play"))
}

pub fn view(g: &Game) -> Page<Msg> {
    let lang = g.lang;
    let c = content();
    let tab = g.journey_tab.min(c.journey.stations.len() - 1);
    let station = &c.journey.stations[tab];
    let tiles: Vec<Element<Msg>> = c
        .journey
        .levels
        .iter()
        .enumerate()
        .filter(|(_, l)| l.station == station.id)
        .map(|(i, l)| tile(g, i, l))
        .collect();
    let columns = if viewport().0 >= 1150.0 { 3 } else { 3 };
    let body = column([
        text(station.blurb.get(lang)).role(Role::OnSurfaceVariant).wrap().fill_width(),
        grid(columns, tiles).gap(14.0).fill_width(),
    ])
    .gap(14.0)
    .fill()
    .scroll()
    .on_tertiary(Msg::OpenBackpack, ui(lang, "journey.backpack"));
    page(ui(lang, "map.journey"))
        .key(("journey", tab))
        .tabs(c.journey.stations.iter().map(|s| s.name.get(lang).to_string()).collect(), tab, Msg::JourneyTab)
        .body(body)
        .on_back(Msg::Back)
}

/// The lemma backpack: what the player has proved, ready to use again.
pub fn backpack(g: &Game) -> Page<Msg> {
    let lang = g.lang;
    let c = content();
    let mut cards: Vec<Element<Msg>> = Vec::new();
    for level in c.journey.levels.iter().filter(|l| l.lemma.is_some()) {
        let got = g.save.solved(&level.id);
        let name = level.lemma.clone().unwrap_or_default();
        let statement = c.lemma_text(level).unwrap_or_default();
        let from = ui(lang, "backpack.from").replace("{level}", level.title.get(lang));
        let lines: Vec<String> = statement.lines().map(str::to_string).collect();
        let height = 70.0 + lines.len() as f32 * MONO_LINE;
        cards.push(
            custom(move |p, r, s| {
                let col = p.colors();
                if s.focused {
                    p.focus_ring(r.x, r.y, r.w, r.h, 14.0, s.pop);
                }
                p.rect(r.x, r.y, r.w, r.h, 14.0, col.surface);
                p.rect(r.x, r.y, 8.0, r.h, 4.0, if got { TEAL } else { col.outline });
                if got {
                    p.text(&name, r.x + 24.0, r.y + 14.0, MONO, Weight::Mono, BRASS_LIGHT);
                    p.text_right(&from, r.right() - 18.0, r.y + 30.0, 22.0, Weight::Regular, col.on_surface_variant);
                    let code: Vec<Line> = lines.iter().map(Line::plain).collect();
                    let mut y = r.y + 54.0;
                    for l in &code {
                        let text: String = l.parts.iter().map(|(s, _)| s.as_str()).collect();
                        p.text(&text, r.x + 24.0, y, MONO, Weight::Mono, PAPER);
                        y += MONO_LINE;
                    }
                } else {
                    p.text_mid("? ? ?", r.x + 24.0, r.cy(), MONO, Weight::Mono, col.faint);
                    p.text_right(&from, r.right() - 18.0, r.cy(), 22.0, Weight::Regular, col.faint);
                }
            })
            .fill_width()
            .height(Size::Fixed(if got { height } else { 76.0 }))
            .focusable(),
        );
    }
    let body = column([text(ui(lang, "backpack.blurb")).role(Role::OnSurfaceVariant).wrap().fill_width()])
        .children(cards)
        .gap(12.0)
        .fill()
        .scroll();
    let _ = common::PAD;
    page(ui(lang, "backpack.title")).body(body).on_back(Msg::Back)
}
