//! Lean Workshop · 机关工坊: learn Lean 4 by fixing machines.
//!
//! `LW_CAPTURE=SCENE LW_SHOT=PATH` opens one scene, saves a screenshot and
//! quits; see `capture::SCENES` and `scripts/capture.sh`.

mod app;
mod art;
mod capture;
mod content;
mod explain;
#[cfg(test)]
mod fit;
mod fx;
mod play;
mod save;
mod views;
mod workshop;

use content::Lang;

/// The interface language, read once.
pub fn lang() -> Lang {
    static LANG: std::sync::OnceLock<Lang> = std::sync::OnceLock::new();
    *LANG.get_or_init(Lang::from_env)
}

fn main() {
    if let Err(e) = content::Content::parse() {
        eprintln!("lean-workshop: {e}");
        std::process::exit(1);
    }
    // `LW_AGREEMENT=FILE`: write random Workshop projects for scripts/workshop-agree.py.
    if let Ok(path) = std::env::var("LW_AGREEMENT") {
        let n = std::env::var("LW_AGREEMENT_N").ok().and_then(|v| v.parse().ok()).unwrap_or(300);
        let cases = workshop::agreement_cases(n, 0x1ea2_2026);
        let json = serde_json::to_string_pretty(&cases).unwrap_or_default();
        if let Err(e) = std::fs::write(&path, json) {
            eprintln!("lean-workshop: {path}: {e}");
            std::process::exit(1);
        }
        return;
    }
    let game = match std::env::var("LW_CAPTURE") {
        Ok(scene) => match capture::setup(&scene, lang()) {
            Ok(g) => g,
            Err(e) => {
                eprintln!("lean-workshop: {e}");
                std::process::exit(2);
            }
        },
        Err(_) => app::Game::new(lang(), save::dir()),
    };
    rayui::run(game);
}
