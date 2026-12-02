//! Screenshots of chosen scenes, for the Store and for checking layouts at
//! every resolution. The scene is set up directly, then rayui's scripted
//! input waits for it to settle, saves the screen and quits.

use crate::app::{Game, Overlay, Route};
use crate::content::{content, Lang};
use crate::play::Play;
use crate::workshop::{Card, Project, Property};

pub const SCENES: [&str; 12] = [
    "map", "journey", "robot-shop", "level-lamp", "level-hood", "level-gate-boss", "level-robot", "backpack", "museum",
    "gauss", "barber", "workshop",
];

fn level(g: &mut Game, id: &str) -> Result<(), String> {
    let i = content().level_index(id).ok_or_else(|| format!("no level {id}"))?;
    g.nav.push(Route::Journey);
    if !g.start_level(i) {
        return Err(format!("level {id} has no Lean data"));
    }
    Ok(())
}

fn exhibit(g: &mut Game, id: &str, step: usize) -> Result<(), String> {
    let i = content().museum.exhibits.iter().position(|e| e.id == id).ok_or_else(|| format!("no exhibit {id}"))?;
    g.museum_tab = content().museum.halls.iter().position(|h| h.id == content().museum.exhibits[i].hall).unwrap_or(0);
    g.nav.push(Route::Museum);
    g.nav.push(Route::Exhibit);
    g.exhibit = i;
    g.step = step.min(content().museum.exhibits[i].steps.len());
    g.step_from = g.step;
    Ok(())
}

/// A game showing `scene`, with progress that makes it look lived in. Nothing is saved.
pub fn setup(scene: &str, lang: Lang) -> Result<Game, String> {
    let mut g = Game::new(lang, None);
    let levels = &content().journey.levels;
    // Most of the Lamp Room solved, the rest still to come.
    for (i, l) in levels.iter().enumerate().take(7) {
        g.save.record(&l.id, [3, 3, 2, 3, 2, 3, 1][i], 1);
    }
    g.save.seen.extend(["not-not", "zero-add", "barber"].map(String::from));
    let mut light = Project::new(0);
    light.rules = vec![2, 0, 1];
    light.property = Property::Returns(3);
    light.proof = vec![Card::Cases, Card::AllRfl];
    g.save.projects.push(light);
    g.save.projects.push(Project::new(1));
    g.map_sel = 0;
    match scene {
        "map" => {}
        "journey" => g.nav.push(Route::Journey),
        "robot-shop" => {
            g.journey_tab = 1;
            g.nav.push(Route::Journey);
        }
        "backpack" => {
            g.nav.push(Route::Journey);
            g.nav.push(Route::Backpack);
        }
        "level-lamp" => {
            level(&mut g, "lamp-fix")?;
            if let Some(crate::play::Session { play: Play::Holes(h), .. }) = &mut g.session {
                h.run();
            }
            g.sim.lamp = true;
            g.say.text = crate::content::ui(lang, "try.lamp_stuck_on").into();
        }
        "level-hood" => {
            level(&mut g, "lamp-hood")?;
            if let Some(crate::play::Session { play: Play::Proof(p), .. }) = &mut g.session {
                let cases = p.level.cards.iter().position(|c| c == "cases b").unwrap_or(0);
                let rfl = p.level.cards.iter().position(|c| c == "rfl").unwrap_or(0);
                p.apply(cases);
                p.apply(rfl);
            }
            g.say.text = crate::content::ui(lang, "proof.closed").replace("{n}", "1");
        }
        "level-gate-boss" => {
            level(&mut g, "gate-boss")?;
            if let Some(crate::play::Session { play: Play::Proof(p), .. }) = &mut g.session {
                let cases = p.level.cards.iter().position(|c| c == "cases a").unwrap_or(0);
                let all = p.level.cards.iter().position(|c| c == "all_goals cases b").unwrap_or(0);
                p.apply(cases);
                p.apply(all);
            }
            g.say.text = crate::content::ui(lang, "proof.split").replace("{n}", "4");
        }
        "level-robot" => {
            for l in levels.iter().take(8) {
                g.save.record(&l.id, 3, 1);
            }
            level(&mut g, "robot-left")?;
            if let Some(crate::play::Session { play: Play::Holes(h), .. }) = &mut g.session {
                h.adjust(0, 1);
                h.adjust(0, 1);
            }
            g.sim.facing = 3;
            g.sim.turned_from = 3.0;
            g.say.text = crate::content::ui(lang, "try.robot_left").into();
        }
        "museum" => {
            g.nav.push(Route::Museum);
        }
        "gauss" => exhibit(&mut g, "gauss", 7)?,
        "barber" => exhibit(&mut g, "barber", 3)?,
        "workshop" => {
            g.nav.push(Route::Workshop);
            g.project = 0;
            g.nav.push(Route::Project(0));
        }
        "icon" => g.nav.push(Route::Art(crate::views::art::Piece::Icon)),
        "cover" => g.nav.push(Route::Art(crate::views::art::Piece::Cover)),
        other => return Err(format!("unknown scene {other}; scenes: {}", SCENES.join(", "))),
    }
    g.overlay = Overlay::None;
    let shot = std::env::var("LW_SHOT").unwrap_or_else(|_| format!("{scene}.png"));
    let wait = std::env::var("LW_WAIT").unwrap_or_else(|_| "20".into());
    std::env::set_var("RAYUI_SCRIPT", format!("wait:{wait},shot:{shot},quit"));
    Ok(g)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_sets_up() {
        for scene in SCENES.iter().chain(&["icon", "cover"]) {
            for lang in [Lang::En, Lang::Zh] {
                setup(scene, lang).unwrap_or_else(|e| panic!("{scene}: {e}"));
            }
        }
    }
}
