//! Settings and the credits.

use crate::app::{Game, Msg};
use crate::content::{content, ui};
use rayui::prelude::*;
use rayui::shell::Page;

pub fn view(g: &Game) -> Page<Msg> {
    let lang = g.lang;
    let s = &g.save.settings;
    let version = option_env!("GIZLET_APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
    let about = ui(lang, "settings.about").replace("{version}", version).replace("{lean}", &content().lean.lean);
    let rows = vec![
        list_row(ui(lang, "settings.sounds")).with_switch(s.sounds).on_press(Msg::ToggleSounds).autofocus().fill_width(),
        list_row(ui(lang, "settings.motion"))
            .detail(ui(lang, "settings.motion_detail"))
            .with_switch(s.motion)
            .on_press(Msg::ToggleMotion)
            .fill_width(),
        list_row(ui(lang, "settings.raw"))
            .detail(ui(lang, "settings.raw_detail"))
            .with_switch(s.lean_raw)
            .on_press(Msg::ToggleRaw)
            .fill_width(),
        list_row(ui(lang, "settings.reset")).detail(ui(lang, "settings.reset_detail")).on_press(Msg::ResetAsk).fill_width(),
        text(about).role(Role::OnSurfaceVariant).style(Type::Caption).wrap().fill_width(),
    ];
    page(ui(lang, "map.settings")).body(column(rows).gap(10.0).fill().scroll()).on_back(Msg::Back)
}
