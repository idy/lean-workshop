//! The screens. Each builds rayui elements from the game's state; custom
//! elements draw the machines, code and goals.

pub mod art;
pub mod common;
pub mod journey;
pub mod level;
pub mod map;
pub mod museum;
pub mod settings;
pub mod workshop;

use crate::app::{Game, Msg, Overlay, Route};
use crate::content::{content, ui, Lang};
use rayui::prelude::*;
use rayui::theme::{Density, DensityKind, TextStyle, TypeScale};

/// Warm brass on dark wood: the workshop's colours.
pub fn theme() -> Theme {
    let colors = ColorScheme {
        dark: true,
        background_top: rgb(0x2a2219),
        background_bottom: rgb(0x15120d),
        surface: rgb(0x2b241b),
        surface_variant: rgb(0x3d3426),
        outline: rgb(0x4d4231),
        on_surface: rgb(0xf3eadc),
        on_surface_variant: rgb(0xc4b6a1),
        faint: rgb(0x8a7f6e),
        primary: rgb(0xeaa645),
        primary_bright: rgb(0xffd98a),
        on_primary: rgb(0x1d1a15),
        error: rgb(0xf2836d),
        success: rgb(0x6bcb94),
        warning: rgb(0xf0c76a),
        shadow: rayui::ffi::Color { r: 0, g: 0, b: 0, a: 150 },
        scrim: rayui::ffi::Color { r: 10, g: 8, b: 5, a: 190 },
    };
    let mut theme = Theme::with_colors(colors);
    // Text at least 30 units (20 px at 640×480) for reading, 24 for hints.
    theme.typography = TypeScale {
        display: TextStyle::new(60.0, Weight::Display),
        headline: TextStyle::new(38.0, Weight::Display),
        title: TextStyle::new(32.0, Weight::Display),
        body: TextStyle::new(30.0, Weight::Regular),
        body_strong: TextStyle::new(30.0, Weight::Bold),
        label: TextStyle::new(28.0, Weight::Bold),
        caption: TextStyle::new(24.0, Weight::Regular),
    };
    theme.density = Density {
        kind: DensityKind::Compact,
        margin: 26.0,
        gap: 12.0,
        padding: 18.0,
        row_height: 68.0,
        control_height: 58.0,
        min_target: 44.0,
        top_bar: 66.0,
        bottom_bar: 60.0,
    };
    theme
}

/// Every string the current language can show, so the font atlases are built
/// once at start rather than while playing.
pub fn seed_text(lang: Lang) -> Vec<String> {
    let c = content();
    let mut out: Vec<String> = c.ui.values().map(|t| t.get(lang).to_string()).collect();
    for s in &c.journey.stations {
        out.push(s.name.get(lang).into());
        out.push(s.blurb.get(lang).into());
    }
    for l in &c.journey.levels {
        for t in [&l.title, &l.brief, &l.lesson] {
            out.push(t.get(lang).into());
        }
        out.extend(l.hints.iter().map(|h| h.get(lang).to_string()));
        out.extend(l.checks.iter().map(|k| k.say.get(lang).to_string()));
    }
    for h in &c.museum.halls {
        out.push(h.name.get(lang).into());
        out.push(h.blurb.get(lang).into());
    }
    for e in &c.museum.exhibits {
        out.push(e.title.get(lang).into());
        out.push(e.plain.get(lang).into());
        out.extend(e.steps.iter().map(|s| s.say.get(lang).to_string()));
    }
    for p in &crate::workshop::PRESETS {
        out.push(match lang {
            Lang::En => p.en.into(),
            Lang::Zh => p.zh.into(),
        });
        out.extend(p.values.iter().map(|v| format!("{}{}", v.1, v.2)));
    }
    for prop in crate::workshop::Property::ALL {
        out.push(prop.describe(lang));
    }
    // Compass directions, app title, boss crown, Lean guillemets and symbols.
    out.push("北东南西 Lean Workshop · 机关工坊 ♛«»→←↔∀∃∧∨¬≠≤≥⊢⟨⟩ℕ✝⊥⋯⋮✓✗★·×".into());
    out
}

pub fn view(g: &Game) -> Element<Msg> {
    if let Route::Art(piece) = g.nav.top() {
        return art::view(*piece);
    }
    let page = match g.nav.top() {
        Route::Map => map::view(g),
        Route::Journey => journey::view(g),
        Route::Level => level::view(g),
        Route::Backpack => journey::backpack(g),
        Route::Museum => museum::view(g),
        Route::Exhibit => museum::exhibit(g),
        Route::Workshop => workshop::list(g),
        Route::Project(_) => workshop::editor(g),
        Route::Settings => settings::view(g),
        Route::Art(_) => unreachable!(),
    };
    page.overlay(overlay(g)).overlay(g.toast.as_ref().map(|(t, n)| toast(t.clone(), *n))).into()
}

fn overlay(g: &Game) -> Option<Element<Msg>> {
    let lang = g.lang;
    match &g.overlay {
        Overlay::None => None,
        Overlay::Brief => {
            let level = g.session.as_ref()?.level();
            Some(
                dialog(level.title.get(lang), level.brief.get(lang))
                    .action(ui(lang, "level.start"), Msg::CloseOverlay)
                    .on_back(Msg::CloseOverlay)
                    .into(),
            )
        }
        Overlay::Hint { index, text } => {
            let total = g.session.as_ref().map_or(3, |s| s.level().hints.len());
            let title = ui(lang, "hint.title").replace("{n}", &index.to_string()).replace("{m}", &total.to_string());
            Some(
                dialog(title, text.clone())
                    .action(ui(lang, "common.close"), Msg::CloseOverlay)
                    .on_back(Msg::CloseOverlay)
                    .into(),
            )
        }
        Overlay::Details => Some(level::details(g)),
        Overlay::Solved { stars } => Some(level::solved(g, *stars)),
        Overlay::ConfirmReset => Some(
            dialog(ui(lang, "settings.reset"), ui(lang, "settings.reset_body"))
                .action(ui(lang, "common.cancel"), Msg::CloseOverlay)
                .danger(ui(lang, "settings.reset_confirm"), Msg::ResetConfirm)
                .on_back(Msg::CloseOverlay)
                .into(),
        ),
        Overlay::ConfirmDelete => Some(
            dialog(ui(lang, "workshop.delete"), ui(lang, "workshop.delete_body"))
                .action(ui(lang, "common.cancel"), Msg::CloseOverlay)
                .danger(ui(lang, "workshop.delete_confirm"), Msg::DeleteConfirm)
                .on_back(Msg::CloseOverlay)
                .into(),
        ),
        Overlay::Rename { keyboard, .. } => Some(keyboard.view(Msg::Kb)),
    }
}
