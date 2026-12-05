//! Text fits the 640×480 screen: every string the game shows is measured with
//! the real fonts, the way raylib measures them, in the space its panel has at
//! the smallest supported screen (960×720 logical units).

use crate::content::{content, ui, Lang, T};
use crate::content::{Edge, LevelData};
use crate::explain::explain;
use crate::views::common::{self, speech_lines, speech_text_width, wrap_text, COLUMNS, MONO, PAD, SPEECH_SIZE};
use rayui::paint::Measure;
use rayui::platform::fonts::Weight;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The logical screen at 640×480.
const VW: f32 = 960.0;
const MARGIN: f32 = 26.0;

#[derive(Clone, Copy)]
enum FontKind {
    Ui(Weight),
    Mono,
}

struct BundledBytes {
    inter: Vec<u8>,
    inter_bold: Vec<u8>,
    grotesk: Vec<u8>,
    droid: Vec<u8>,
}

fn rayui_fonts_dir() -> PathBuf {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let out = std::process::Command::new(cargo)
        .args([
            "metadata",
            "--locked",
            "--offline",
            "--format-version",
            "1",
            "--filter-platform",
            env!("LW_TARGET"),
            "--manifest-path",
        ])
        .arg(&manifest)
        .output()
        .expect("cargo metadata runs");
    assert!(out.status.success(), "cargo metadata failed: {}", String::from_utf8_lossy(&out.stderr));
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid cargo metadata json");
    let manifest_path = meta["packages"]
        .as_array()
        .expect("packages array")
        .iter()
        .find(|p| p["name"].as_str() == Some("rayui"))
        .and_then(|p| p["manifest_path"].as_str())
        .expect("rayui package in cargo metadata");
    Path::new(manifest_path).parent().expect("rayui dir").join("fonts")
}

fn bundled_bytes() -> &'static BundledBytes {
    static BYTES: OnceLock<BundledBytes> = OnceLock::new();
    BYTES.get_or_init(|| {
        let dir = rayui_fonts_dir();
        BundledBytes {
            inter: std::fs::read(dir.join("Inter-Regular.ttf")).expect("read Inter-Regular.ttf"),
            inter_bold: std::fs::read(dir.join("Inter-SemiBold.ttf")).expect("read Inter-SemiBold.ttf"),
            grotesk: std::fs::read(dir.join("SpaceGrotesk-Bold.ttf")).expect("read SpaceGrotesk-Bold.ttf"),
            droid: std::fs::read(dir.join("DroidSansFallbackFull.ttf")).expect("read DroidSansFallbackFull.ttf"),
        }
    })
}

struct Face<'a> {
    face: ttf_parser::Face<'a>,
    /// raylib scales a face so ascender − descender is the pixel size.
    height: f32,
}

impl<'a> Face<'a> {
    fn new(data: &'a [u8]) -> Self {
        let face = ttf_parser::Face::parse(data, 0).expect("font parses");
        let metrics = face.tables().hhea;
        let height = (metrics.ascender - metrics.descender) as f32;
        Face { face, height }
    }

    fn advance(&self, c: char, size: f32) -> Option<f32> {
        let g = self.face.glyph_index(c)?;
        Some(self.face.glyph_hor_advance(g)? as f32 * size / self.height)
    }
}

struct Fonts<'a> {
    regular: Face<'a>,
    bold: Face<'a>,
    display: Face<'a>,
    mono: Face<'a>,
    cjk: Face<'a>,
    system_ui: bool,
}

impl Fonts<'_> {
    fn width_for(&self, text: &str, size: f32, kind: FontKind) -> f32 {
        let (latin, is_mono) = match kind {
            FontKind::Ui(Weight::Regular) => (&self.regular, false),
            FontKind::Ui(Weight::Bold) => (&self.bold, false),
            FontKind::Ui(Weight::Display) => (&self.display, false),
            FontKind::Mono => (&self.mono, true),
        };
        text.chars()
            .map(|c| {
                let face = if (c as u32) < 0x2E80 {
                    latin
                } else if self.system_ui {
                    if is_mono { &self.regular } else { latin }
                } else {
                    &self.cjk
                };
                face.advance(c, size).or_else(|| latin.advance('?', size)).unwrap()
            })
            .sum()
    }
}

impl Measure for Fonts<'_> {
    fn text_width(&mut self, text: &str, size: f32, weight: Weight) -> f32 {
        self.width_for(text, size, FontKind::Ui(weight))
    }
}

fn fonts() -> Fonts<'static> {
    let b = bundled_bytes();
    Fonts {
        regular: Face::new(&b.inter),
        bold: Face::new(&b.inter_bold),
        display: Face::new(&b.grotesk),
        mono: Face::new(crate::mono::FONT_BYTES),
        cjk: Face::new(&b.droid),
        system_ui: false,
    }
}

/// Kaka's speech on a level (left column) or exhibit page.
fn level_left() -> f32 {
    (VW * 0.31).clamp(290.0, 560.0)
}

fn museum_left() -> f32 {
    (VW * 0.33).clamp(300.0, 600.0)
}

fn langs() -> [Lang; 2] {
    [Lang::En, Lang::Zh]
}

/// What Kaka may say on a level page, in one language.
fn level_sayings(lang: Lang) -> Vec<String> {
    let mut out = Vec::new();
    for (key, t) in &content().ui {
        if ["try.", "proof.", "explain.", "level.ready", "level.fixed", "level.fill_first"].iter().any(|p| key.starts_with(p)) {
            out.push(t.get(lang).replace("{n}", "4").replace("{name}", "Track.up"));
        }
    }
    // Every answer Lean gave, told the way the app tells it (Game::run and Game::card).
    for level in &content().journey.levels {
        match content().lean.levels.get(&level.id) {
            Some(LevelData::Variants { variants, .. }) => {
                for v in variants {
                    if let Some(e) = v.code.first() {
                        out.push(explain(lang, e));
                    } else if let Some(k) = v.checks.iter().position(Option::is_some) {
                        let failed = ui(lang, "level.check_failed").replace("{check}", level.checks[k].say.get(lang));
                        out.push(format!("{failed} {}", explain(lang, v.checks[k].as_deref().unwrap_or(""))));
                    }
                }
            }
            Some(LevelData::Graph { nodes }) => {
                for n in nodes {
                    for e in &n.edges {
                        if let Edge::Error { error } = e {
                            out.push(explain(lang, error));
                        }
                    }
                }
            }
            None => {}
        }
    }
    out.sort();
    out.dedup();
    out
}

fn museum_sayings(lang: Lang) -> Vec<String> {
    let mut out = Vec::new();
    for ex in &content().museum.exhibits {
        out.push(ex.plain.get(lang).to_string());
        for (i, s) in ex.steps.iter().enumerate() {
            let say = s.say.get(lang).to_string();
            out.push(if i + 1 == ex.steps.len() { format!("{say} {}", ui(lang, "museum.qed")) } else { say });
        }
    }
    out
}

fn check_speech(m: &mut Fonts, texts: &[String], box_w: f32, bad: &mut Vec<String>) {
    let w = speech_text_width(box_w);
    for t in texts {
        let lines = wrap_text(m, t, w, SPEECH_SIZE, Weight::Regular);
        if lines.len() > speech_lines() {
            bad.push(format!("speech has {} lines (max {}): {t}", lines.len(), speech_lines()));
        }
    }
}

fn check_width(m: &mut Fonts, what: &str, text: &str, max: f32, size: f32, kind: FontKind, bad: &mut Vec<String>) {
    let w = m.width_for(text, size, kind);
    if w > max {
        bad.push(format!("{what} is {w:.0} wide (max {max:.0}): {text}"));
    }
}

fn both(t: &T) -> [&str; 2] {
    [t.get(Lang::En), t.get(Lang::Zh)]
}

#[test]
fn every_string_fits_at_640x480() {
    check_layout(fonts());
    if let Some(dir) = std::env::var_os("LW_TEST_FONT_DIR") {
        let dir = std::path::Path::new(&dir);
        let regular = std::fs::read(dir.join("GizletSans-Regular.ttf")).unwrap();
        let bold = std::fs::read(dir.join("GizletSans-Bold.ttf")).unwrap();
        check_layout(Fonts {
            regular: Face::new(&regular),
            bold: Face::new(&bold),
            display: Face::new(&bold),
            system_ui: true,
            ..fonts()
        });
    }
}

fn check_layout(mut m: Fonts<'_>) {
    let mut bad = Vec::new();
    for lang in langs() {
        check_speech(&mut m, &level_sayings(lang), level_left(), &mut bad);
        check_speech(&mut m, &museum_sayings(lang), museum_left(), &mut bad);
    }
    // Level tiles: three columns, the title at 32 on one line.
    let tile_w = (VW - 2.0 * MARGIN - 2.0 * 14.0) / 3.0 - 32.0;
    // The right column of a level, and the checks panel inside it.
    let right = VW - 2.0 * MARGIN - level_left() - 12.0;
    let museum_right = VW - 2.0 * MARGIN - museum_left() - 12.0;
    for level in &content().journey.levels {
        for t in both(&level.title) {
            check_width(&mut m, &format!("{} title", level.id), t, tile_w, 32.0, FontKind::Ui(Weight::Display), &mut bad);
        }
        for check in &level.checks {
            for t in both(&check.say) {
                check_width(
                    &mut m,
                    &format!("{} check", level.id),
                    t,
                    right - PAD * 2.0 - 34.0,
                    26.0,
                    FontKind::Ui(Weight::Regular),
                    &mut bad,
                );
            }
        }
        // Code with the longest option in every hole, and proof headers.
        let mut code: Vec<String> = level.header_lines().iter().map(|s| s.to_string()).collect();
        for line in level.shown_code().lines() {
            let mut l = line.to_string();
            for (i, h) in level.holes.iter().enumerate() {
                let longest = h.options.iter().max_by_key(|o| o.chars().count()).cloned().unwrap_or_default();
                l = l.replace(&format!("{{{i}}}"), &longest);
            }
            code.push(l);
        }
        code.extend(level.cards.iter().map(|c| format!("  {c}")));
        for l in code {
            if l.chars().count() > COLUMNS {
                bad.push(format!("{} code line over {COLUMNS} columns: {l}", level.id));
            }
            check_width(&mut m, &format!("{} code", level.id), &l, right - PAD * 2.0, MONO, FontKind::Mono, &mut bad);
        }
    }
    for ex in &content().museum.exhibits {
        let mut code: Vec<String> = ex.header_lines().iter().map(|s| s.to_string()).collect();
        code.extend(ex.steps.iter().map(|s| format!("  {}", s.tac)));
        for l in code {
            check_width(&mut m, &format!("{} code", ex.id), &l, museum_right - PAD * 2.0, MONO, FontKind::Mono, &mut bad);
        }
    }
    // Lean's goals wrap to the panel's columns.
    for data in content().lean.exhibits.values() {
        for g in data.states.iter().flatten() {
            for l in g.lines().flat_map(|l| common::wrap_code(l, COLUMNS)) {
                check_width(&mut m, "goal", &l, museum_right - PAD * 2.0, MONO, FontKind::Mono, &mut bad);
            }
        }
    }
    // The map's blurbs sit on one line across the map.
    for key in ["map.journey_blurb", "map.museum_blurb", "map.workshop_blurb"] {
        for lang in langs() {
            check_width(&mut m, key, ui(lang, key), VW - 2.0 * MARGIN - 40.0, 26.0, FontKind::Ui(Weight::Regular), &mut bad);
        }
    }
    assert!(bad.is_empty(), "{} strings do not fit:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn the_measure_matches_monospace_advance() {
    let m = fonts();
    let w = m.width_for("abcdefghij", MONO, FontKind::Mono);
    let per = w / 10.0 / MONO;
    assert!((per - crate::views::level::ADVANCE).abs() < 0.05, "JuliaMono advance is {per}");
    for symbol in " →∀⊢ℕ⟨⟩↔¬∧".chars() {
        assert_eq!(m.mono.advance(symbol, MONO), m.mono.advance('a', MONO), "{symbol}");
    }
}
