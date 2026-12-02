//! Progress and settings, as JSON in `GIZLET_SAVE_DIR`.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct LevelRecord {
    /// 1 to 3 once solved.
    pub stars: u8,
    /// The fewest steps or Lean runs it was solved in.
    pub best: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub sounds: bool,
    /// Full animations; off keeps the screen from shaking and drops confetti.
    pub motion: bool,
    /// Show Lean's own messages before the friendly ones.
    pub lean_raw: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { sounds: true, motion: true, lean_raw: false }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Save {
    pub levels: BTreeMap<String, LevelRecord>,
    /// Exhibits looked at to the end.
    pub seen: BTreeSet<String>,
    pub projects: Vec<crate::workshop::Project>,
    pub settings: Settings,
}

impl Save {
    pub fn stars(&self, level: &str) -> u8 {
        self.levels.get(level).map_or(0, |r| r.stars)
    }

    pub fn solved(&self, level: &str) -> bool {
        self.stars(level) > 0
    }

    /// Keeps the better of the stored and the new result.
    pub fn record(&mut self, level: &str, stars: u8, steps: u32) {
        let r = self.levels.entry(level.to_string()).or_default();
        r.best = if r.stars == 0 { steps } else { r.best.min(steps) };
        r.stars = r.stars.max(stars);
    }

    pub fn total_stars(&self) -> u32 {
        self.levels.values().map(|r| r.stars as u32).sum()
    }
}

/// Where saves live: `GIZLET_SAVE_DIR`, which the Launchers and Gizlet OS set,
/// or a per-user folder when the game runs on its own.
pub fn dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("GIZLET_SAVE_DIR").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(d));
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
    if cfg!(windows) {
        std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("LeanWorkshop"))
    } else if cfg!(target_os = "macos") {
        home.map(|h| h.join("Library/Application Support/Lean Workshop"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home.map(|h| h.join(".local/share")))
            .map(|d| d.join("lean-workshop"))
    }
}

pub fn load(dir: &Path) -> Save {
    std::fs::read_to_string(dir.join("progress.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Writes atomically: a crash mid-write leaves the old save.
pub fn store(dir: &Path, save: &Save) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join("progress.json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(save).unwrap_or_default())?;
    std::fs::rename(tmp, dir.join("progress.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_keep_the_best_result() {
        let mut s = Save::default();
        s.record("a", 1, 5);
        s.record("a", 3, 7);
        s.record("a", 2, 2);
        assert_eq!(s.levels["a"], LevelRecord { stars: 3, best: 2 });
        assert_eq!(s.total_stars(), 3);
    }

    #[test]
    fn saves_round_trip_and_tolerate_old_files() {
        let dir = std::env::temp_dir().join(format!("lw-save-{}", std::process::id()));
        let mut s = Save::default();
        s.record("lamp-fix", 2, 1);
        s.seen.insert("gauss".into());
        store(&dir, &s).unwrap();
        assert_eq!(load(&dir), s);
        std::fs::write(dir.join("progress.json"), r#"{"levels":{"x":{"stars":1,"best":3}}}"#).unwrap();
        let old = load(&dir);
        assert_eq!(old.stars("x"), 1);
        assert!(old.settings.sounds);
        let _ = std::fs::remove_dir_all(dir);
    }
}
