//! The game's content, compiled into the binary: the Journey and the Museum
//! from `content/*.toml`, the interface's strings from `content/ui.toml`, and
//! Lean's answers from `data/lean.json` (written by `scripts/lean-gen.py`).

use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The language of the interface. Lean code is never translated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
}

impl Lang {
    /// From `GIZLET_LANG`, then `LANG`, as rayui's own strings are chosen.
    pub fn from_env() -> Lang {
        let tag = std::env::var("GIZLET_LANG").or_else(|_| std::env::var("LANG")).unwrap_or_default();
        Lang::for_tag(&tag)
    }

    pub fn for_tag(tag: &str) -> Lang {
        if tag.to_ascii_lowercase().starts_with("zh") {
            Lang::Zh
        } else {
            Lang::En
        }
    }
}

/// Text in each language.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct T {
    pub en: String,
    pub zh: String,
}

impl T {
    pub fn get(&self, lang: Lang) -> &str {
        match lang {
            Lang::En => &self.en,
            Lang::Zh => &self.zh,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Rule cards: each hole is an answer of a function.
    Rules,
    /// A missing piece of code.
    Fill,
    /// Choose values that break a claim.
    Counter,
    /// Prove a statement with tactic cards.
    Proof,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Machine {
    Lamp,
    Track,
    Gate,
    Gremlin,
    Robot,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Station {
    pub id: String,
    pub name: T,
    pub blurb: T,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Hole {
    pub options: Vec<String>,
    /// The option shown at first; -1 leaves the hole empty.
    pub start: i32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Check {
    pub say: T,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Level {
    pub id: String,
    pub station: String,
    pub kind: Kind,
    pub machine: Machine,
    #[serde(default)]
    pub boss: bool,
    pub title: T,
    pub brief: T,
    pub lesson: T,
    #[serde(default)]
    pub code: String,
    /// What the code panel shows, when it differs from the code Lean checks.
    #[serde(default)]
    pub show: Option<String>,
    #[serde(default)]
    pub holes: Vec<Hole>,
    #[serde(default)]
    pub checks: Vec<Check>,
    #[serde(default)]
    pub header: Option<String>,
    #[serde(default)]
    pub cards: Vec<String>,
    #[serde(default)]
    pub lemma: Option<String>,
    pub hints: Vec<T>,
    pub par: u32,
}

impl Level {
    /// The code panel's text, with holes as `{0}`, `{1}`...
    pub fn shown_code(&self) -> &str {
        self.show.as_deref().unwrap_or(&self.code).trim_matches('\n')
    }

    pub fn header_lines(&self) -> Vec<&str> {
        self.header.as_deref().unwrap_or("").trim_matches('\n').lines().collect()
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Journey {
    pub snippets: BTreeMap<String, String>,
    pub stations: Vec<Station>,
    pub levels: Vec<Level>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Hall {
    pub id: String,
    pub name: T,
    pub blurb: T,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Step {
    pub tac: String,
    pub say: T,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Exhibit {
    pub id: String,
    pub hall: String,
    pub title: T,
    pub plain: T,
    #[serde(default)]
    pub core: Option<String>,
    #[serde(default)]
    pub illustration: Option<String>,
    pub header: String,
    pub steps: Vec<Step>,
}

impl Exhibit {
    pub fn header_lines(&self) -> Vec<&str> {
        self.header.trim_matches('\n').lines().collect()
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Museum {
    pub halls: Vec<Hall>,
    pub exhibits: Vec<Exhibit>,
}

/// What Lean said about one combination of hole options.
#[derive(Clone, Debug, Deserialize)]
pub struct VariantResult {
    /// Errors in the code itself.
    pub code: Vec<String>,
    /// Each check's error, or None when it passed.
    pub checks: Vec<Option<String>>,
}

impl VariantResult {
    pub fn passes(&self) -> bool {
        self.code.is_empty() && self.checks.iter().all(Option::is_none)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum Edge {
    To { to: usize },
    Error { error: String },
}

/// A proof state: the open goals as Lean prints them, and what each card does.
#[derive(Clone, Debug, Deserialize)]
pub struct Node {
    pub goals: Vec<String>,
    /// One per card, in the level's card order; empty when the state was not explored.
    pub edges: Vec<Edge>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum LevelData {
    Variants { sizes: Vec<usize>, variants: Vec<VariantResult> },
    Graph { nodes: Vec<Node> },
}

#[derive(Clone, Debug, Deserialize)]
pub struct ExhibitData {
    /// The goals before the first step and after each step.
    pub states: Vec<Vec<String>>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LeanData {
    pub lean: String,
    pub levels: BTreeMap<String, LevelData>,
    pub exhibits: BTreeMap<String, ExhibitData>,
}

pub struct Content {
    pub journey: Journey,
    pub museum: Museum,
    pub lean: LeanData,
    pub ui: BTreeMap<String, T>,
}

pub const JOURNEY_TOML: &str = include_str!("../content/journey.toml");
pub const MUSEUM_TOML: &str = include_str!("../content/museum.toml");
pub const UI_TOML: &str = include_str!("../content/ui.toml");
pub const LEAN_JSON: &str = include_str!("../data/lean.json");

impl Content {
    pub fn parse() -> Result<Content, String> {
        let journey: Journey = toml::from_str(JOURNEY_TOML).map_err(|e| format!("content/journey.toml: {e}"))?;
        let museum: Museum = toml::from_str(MUSEUM_TOML).map_err(|e| format!("content/museum.toml: {e}"))?;
        let ui: BTreeMap<String, T> = toml::from_str(UI_TOML).map_err(|e| format!("content/ui.toml: {e}"))?;
        let lean: LeanData = serde_json::from_str(LEAN_JSON).map_err(|e| format!("data/lean.json: {e}"))?;
        Ok(Content { journey, museum, lean, ui })
    }

    #[cfg(test)]
    pub fn level(&self, id: &str) -> Option<&Level> {
        self.journey.levels.iter().find(|l| l.id == id)
    }

    pub fn level_index(&self, id: &str) -> Option<usize> {
        self.journey.levels.iter().position(|l| l.id == id)
    }

    pub fn levels_of<'a>(&'a self, station: &'a str) -> impl Iterator<Item = &'a Level> + 'a {
        self.journey.levels.iter().filter(move |l| l.station == station)
    }

    /// A lemma's statement, as the backpack shows it: the snippet that defines it, or the proof level's header.
    pub fn lemma_text(&self, level: &Level) -> Option<String> {
        let name = level.lemma.as_ref()?;
        let text = match self.journey.snippets.get(name) {
            Some(s) => s.trim_matches('\n').split(":= by").next().unwrap_or("").trim_end().to_string(),
            None => level.header.as_deref()?.trim_matches('\n').trim_end_matches(":= by").trim_end().to_string(),
        };
        Some(text)
    }
}

/// The content, parsed once.
pub fn content() -> &'static Content {
    static CONTENT: OnceLock<Content> = OnceLock::new();
    CONTENT.get_or_init(|| Content::parse().unwrap_or_else(|e| panic!("bad content: {e}")))
}

/// An interface string from `content/ui.toml`; the key itself when it is missing.
pub fn ui(lang: Lang, key: &str) -> &'static str {
    match content().ui.get(key) {
        Some(t) => t.get(lang),
        None => {
            debug_assert!(false, "missing ui string {key}");
            "?"
        }
    }
}
