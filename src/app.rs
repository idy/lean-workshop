//! The app: its pages, its state, and what each button does.

use crate::content::{content, ui, Kind, Lang, Machine};
use crate::fx::{Effects, Kind as FxKind};
use crate::play::{Applied, Play, Session};
use crate::save::{self, Save};
use crate::sound::{self, GameSfx};
use crate::workshop::{Card, Outcome, Project, Property, PRESETS};
use rayui::prelude::*;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Route {
    Map,
    Journey,
    Level,
    Backpack,
    Museum,
    Exhibit,
    Workshop,
    Project(usize),
    Settings,
    /// Store art, drawn full screen by `LW_CAPTURE=icon|cover`.
    Art(crate::views::art::Piece),
}

#[derive(Clone, Debug)]
pub enum Msg {
    Back,
    MapMove(i8),
    MapEnter,
    OpenSettings,
    JourneyTab(usize),
    OpenLevel(usize),
    OpenBackpack,
    MuseumTab(usize),
    OpenExhibit(usize),
    // A level.
    HoleAdjust(usize, i8),
    Run,
    Try,
    Card(usize),
    Undo,
    Details,
    Hint,
    CloseOverlay,
    NextLevel,
    Replay,
    // An exhibit.
    Step(i8),
    // The Workshop.
    NewProject,
    OpenProject(usize),
    Preset(i8),
    Count(i8),
    Rule(usize, i8),
    Prop(i8),
    WCard(usize),
    WUndo,
    Export,
    Rename(usize),
    Kb(KeyboardMsg),
    DeleteAsk,
    DeleteConfirm,
    // Settings.
    ToggleSounds,
    ToggleMotion,
    ToggleRaw,
    ResetAsk,
    ResetConfirm,
}

pub enum Overlay {
    None,
    /// A level's brief, shown when it opens.
    Brief,
    /// A hint: which one (1-based) and its text.
    Hint { index: u8, text: String },
    /// Lean's own words and every open goal.
    Details,
    /// A level finished: its stars.
    Solved { stars: u8 },
    ConfirmReset,
    ConfirmDelete,
    Rename { value: usize, keyboard: Keyboard },
}

/// What Kaka says on the level page, and how Kaka feels about it.
#[derive(Clone, Debug)]
pub struct Say {
    pub text: String,
    pub mood: crate::art::Mood,
    /// Lean's message behind it, for the details.
    pub lean: Option<String>,
}

/// The machine on a holes level, as the player last tried it.
#[derive(Clone, Debug, Default)]
pub struct Sim {
    pub lamp: bool,
    pub right: bool,
    pub jam: bool,
    /// The gate's input pair: a and b.
    pub inputs: (bool, bool),
    pub gate_open: Option<bool>,
    /// The robot's direction, in quarter turns, and when it last turned from where.
    pub facing: usize,
    pub turned_from: f32,
    pub turned_at: f64,
    /// When the gremlin was beaten.
    pub beaten_at: Option<f64>,
    pub tries: u32,
}

pub struct Game {
    pub lang: Lang,
    pub nav: Nav<Route>,
    pub save: Save,
    save_dir: Option<PathBuf>,
    pub map_sel: usize,
    pub map_from: usize,
    pub map_moved_at: f64,
    pub journey_tab: usize,
    pub museum_tab: usize,
    pub session: Option<Session>,
    pub level_index: usize,
    pub say: Say,
    pub sim: Sim,
    pub exhibit: usize,
    pub step: usize,
    /// The step before the last change, and when it changed, for the illustration's animation.
    pub step_from: usize,
    pub step_at: f64,
    pub project: usize,
    pub fx: Effects,
    pub overlay: Overlay,
    pub toast: Option<(String, u32)>,
    toasts: u32,
    pub now: f64,
}

impl Game {
    pub fn new(lang: Lang, save_dir: Option<PathBuf>) -> Game {
        let save = save_dir.as_deref().map(save::load).unwrap_or_default();
        let motion = save.settings.motion;
        Game {
            lang,
            nav: Nav::new(Route::Map),
            save,
            save_dir,
            map_sel: 0,
            map_from: 0,
            map_moved_at: f64::NEG_INFINITY,
            journey_tab: 0,
            museum_tab: 0,
            session: None,
            level_index: 0,
            say: Say { text: String::new(), mood: crate::art::Mood::Idle, lean: None },
            sim: Sim::default(),
            exhibit: 0,
            step: 0,
            step_from: 0,
            step_at: f64::NEG_INFINITY,
            project: 0,
            fx: Effects { list: Vec::new(), motion },
            overlay: Overlay::None,
            toast: None,
            toasts: 0,
            now: 0.0,
        }
    }

    fn persist(&self) {
        if let Some(dir) = &self.save_dir {
            if let Err(e) = save::store(dir, &self.save) {
                eprintln!("lean-workshop: could not save progress in {}: {e}", dir.display());
            }
        }
    }

    pub fn show(&mut self, text: impl Into<String>) {
        self.toasts += 1;
        self.toast = Some((text.into(), self.toasts));
    }

    /// A level can be played once the one before it is solved.
    pub fn unlocked(&self, index: usize) -> bool {
        index == 0 || content().journey.levels.get(index - 1).is_some_and(|l| self.save.solved(&l.id))
    }

    fn play_sfx(&self, sfx: GameSfx) {
        if self.save.settings.sounds {
            sound::play(sfx);
        }
    }

    pub fn open_level(&mut self, index: usize) {
        if self.start_level(index) {
            self.play_sfx(GameSfx::Open);
        }
    }

    /// Starts level `index` and shows its page; false when it does not exist.
    pub fn start_level(&mut self, index: usize) -> bool {
        let Some(level) = content().journey.levels.get(index) else { return false };
        let Some(session) = Session::start(level) else { return false };
        self.level_index = index;
        self.journey_tab = content().journey.stations.iter().position(|s| s.id == level.station).unwrap_or(0);
        self.session = Some(session);
        self.sim = Sim::default();
        if level.machine == Machine::Gate {
            self.sim.inputs = (true, true);
        }
        let ready = if level.kind == Kind::Proof { "level.ready_proof" } else { "level.ready" };
        self.say = Say { text: ui(self.lang, ready).to_string(), mood: crate::art::Mood::Idle, lean: None };
        self.overlay = Overlay::Brief;
        if *self.nav.top() == Route::Level {
            self.nav.replace(Route::Level);
        } else {
            self.nav.push(Route::Level);
        }
        true
    }

    fn solved(&mut self, cx: &mut Cx) {
        let Some(s) = &self.session else { return };
        let stars = s.stars();
        let id = s.level().id.clone();
        let effort = s.effort();
        self.save.record(&id, stars, effort);
        self.persist();
        self.fx.add(FxKind::Stamp, cx.now);
        self.fx.add(FxKind::Confetti, cx.now);
        self.say.mood = crate::art::Mood::Happy;
        self.overlay = Overlay::Solved { stars };
        self.play_sfx(GameSfx::Solved);
    }

    fn refuse(&mut self, lean: String, cx: &mut Cx) {
        self.fx.add(FxKind::Smoke, cx.now);
        let text = if self.save.settings.lean_raw {
            lean.lines().take(4).collect::<Vec<_>>().join(" ")
        } else {
            crate::explain::explain(self.lang, &lean)
        };
        self.say = Say { text, mood: crate::art::Mood::Worried, lean: Some(lean) };
        self.play_sfx(GameSfx::Refuse);
    }

    fn run(&mut self, cx: &mut Cx) {
        let lang = self.lang;
        let Some(Session { play: Play::Holes(h), .. }) = &mut self.session else { return };
        if h.complete().is_none() {
            self.say = Say { text: ui(lang, "level.fill_first").into(), mood: crate::art::Mood::Worried, lean: None };
            self.play_sfx(GameSfx::Refuse);
            return;
        }
        let run = h.run().cloned();
        let level = h.level;
        let Some(run) = run else { return };
        if run.passes() {
            self.fx.add(FxKind::Gears, cx.now);
            if level.kind == Kind::Counter {
                self.sim.beaten_at = Some(cx.now);
            }
            self.say = Say { text: ui(lang, "level.fixed").into(), mood: crate::art::Mood::Happy, lean: None };
            self.solved(cx);
            return;
        }
        let (lean, which) = match run.result.code.first() {
            Some(e) => (e.clone(), None),
            None => {
                let k = run.result.checks.iter().position(Option::is_some).unwrap_or(0);
                (run.result.checks[k].clone().unwrap_or_default(), Some(k))
            }
        };
        self.refuse(lean, cx);
        if let Some(k) = which {
            let failed = level.checks[k].say.get(lang);
            self.say.text = format!("{} {}", ui(lang, "level.check_failed").replace("{check}", failed), self.say.text);
        }
    }

    /// Works the machine once with the current rule cards, without asking Lean.
    fn try_machine(&mut self, cx: &mut Cx) {
        let lang = self.lang;
        let Some(Session { play: Play::Holes(h), .. }) = &self.session else { return };
        let level = h.level;
        let opt = |i: usize| h.option(i);
        self.sim.tries += 1;
        self.sim.jam = false;
        let say = |s: &mut Say, key: &str| {
            *s = Say { text: ui(lang, key).into(), mood: crate::art::Mood::Idle, lean: None };
        };
        match level.machine {
            Machine::Lamp => {
                let card = if self.sim.lamp { 1 } else { 0 };
                match opt(card) {
                    Some(v) => {
                        let before = self.sim.lamp;
                        self.sim.lamp = v == "true";
                        let key = match (before, self.sim.lamp) {
                            (true, true) => "try.lamp_stuck_on",
                            (false, false) => "try.lamp_stuck_off",
                            (false, true) => "try.lamp_on",
                            (true, false) => "try.lamp_off",
                        };
                        say(&mut self.say, key);
                    }
                    None => say(&mut self.say, "try.empty"),
                }
            }
            Machine::Track => {
                if !self.sim.right {
                    self.sim.right = true;
                    say(&mut self.say, "try.track_right");
                } else {
                    match opt(0) {
                        Some(".left") => {
                            self.sim.right = false;
                            say(&mut self.say, "try.track_left");
                        }
                        Some(".right") => say(&mut self.say, "try.track_stuck"),
                        Some(_) => {
                            self.sim.jam = true;
                            self.fx.add(FxKind::Smoke, cx.now);
                            say(&mut self.say, "try.track_jam");
                        }
                        None => say(&mut self.say, "try.empty"),
                    }
                }
            }
            Machine::Gate => {
                let pairs = [(false, false), (false, true), (true, false), (true, true)];
                let i = (pairs.iter().position(|p| *p == self.sim.inputs).unwrap_or(3) + 1) % 4;
                self.sim.inputs = pairs[i];
                self.sim.gate_open = opt(i).map(|v| v == "true");
                let key = match self.sim.gate_open {
                    Some(true) => "try.gate_open",
                    Some(false) => "try.gate_closed",
                    None => "try.empty",
                };
                say(&mut self.say, key);
            }
            Machine::Gremlin => {
                let a = opt(0) == Some("true");
                let b = opt(1) == Some("true");
                let key = if (a || b) != a { "try.gremlin_wrong" } else { "try.gremlin_right" };
                say(&mut self.say, key);
            }
            Machine::Robot => {
                let from = self.sim.facing;
                let to = if level.id == "robot-uturn" {
                    let f = |name: Option<&str>, d: usize| match name {
                        Some("turnRight") => Some((d + 1) % 4),
                        Some("turnLeft") => Some((d + 3) % 4),
                        Some("id") => Some(d),
                        _ => None,
                    };
                    f(opt(1), from).and_then(|d| f(opt(0), d))
                } else {
                    opt(from).and_then(crate::art::dir_index)
                };
                match to {
                    Some(to) => {
                        self.sim.turned_from = self.sim.facing as f32;
                        self.sim.turned_at = cx.now;
                        self.sim.facing = to;
                        let turn = (to + 4 - from) % 4;
                        let key = ["try.robot_stay", "try.robot_right", "try.robot_back", "try.robot_left"][turn];
                        say(&mut self.say, key);
                    }
                    None => say(&mut self.say, "try.empty"),
                }
            }
        }
        self.play_sfx(GameSfx::Step);
    }

    fn card(&mut self, card: usize, cx: &mut Cx) {
        let lang = self.lang;
        let Some(Session { play: Play::Proof(p), .. }) = &mut self.session else { return };
        match p.apply(card) {
            Applied::Moved { before, after } => {
                self.fx.add(FxKind::Gears, cx.now);
                if after > before {
                    self.fx.add(FxKind::Split(after.min(255) as u8), cx.now);
                }
                let key = if after > before {
                    "proof.split"
                } else if after < before {
                    "proof.closed"
                } else {
                    "proof.changed"
                };
                self.say = Say {
                    text: ui(lang, key).replace("{n}", &after.to_string()),
                    mood: crate::art::Mood::Idle,
                    lean: None,
                };
                self.play_sfx(GameSfx::Step);
            }
            Applied::Solved => {
                self.fx.add(FxKind::Gears, cx.now);
                self.say = Say { text: ui(lang, "level.fixed").into(), mood: crate::art::Mood::Happy, lean: None };
                self.solved(cx);
            }
            Applied::Refused(e) => self.refuse(e, cx),
            Applied::TooDeep => {
                self.fx.add(FxKind::Smoke, cx.now);
                self.say = Say { text: ui(lang, "explain.too_deep").into(), mood: crate::art::Mood::Worried, lean: None };
                self.play_sfx(GameSfx::Refuse);
            }
        }
    }

    pub fn project_mut(&mut self) -> Option<&mut Project> {
        self.save.projects.get_mut(self.project)
    }

    fn edit_project(&mut self, f: impl FnOnce(&mut Project)) {
        if let Some(p) = self.project_mut() {
            f(p);
            p.normalize();
        }
        self.persist();
    }

    fn export(&mut self) {
        let lang = self.lang;
        let Some(p) = self.save.projects.get(self.project) else { return };
        let text = p.export(lang);
        let name = p.file_name(self.project);
        let Some(dir) = self.save_dir.clone() else {
            self.show(ui(lang, "workshop.export_failed"));
            return;
        };
        let dir = dir.join("workshop");
        match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join(&name), text)) {
            Ok(()) => self.show(ui(lang, "workshop.exported").replace("{file}", &format!("workshop/{name}"))),
            Err(_) => self.show(ui(lang, "workshop.export_failed")),
        }
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        crate::mono::clear();
    }
}

impl App for Game {
    type Msg = Msg;

    fn title(&self) -> String {
        "Lean Workshop · 机关工坊".into()
    }

    fn theme(&self) -> Theme {
        crate::views::theme()
    }

    fn sounds(&self) -> bool {
        self.save.settings.sounds
    }

    fn seed_text(&self) -> Vec<String> {
        let texts = crate::views::seed_text(self.lang);
        crate::mono::seed(&texts);
        texts
    }

    fn tick(&mut self, cx: &mut Cx) -> bool {
        self.now = cx.now;
        let mut busy = self.fx.active(cx.now);
        busy |= cx.now - self.map_moved_at < crate::views::map::WALK_SECONDS as f64;
        busy |= cx.now - self.sim.turned_at < 0.5;
        busy |= self.sim.beaten_at.is_some_and(|at| cx.now - at < 1.5);
        busy |= cx.now - self.step_at < 0.8;
        // Kaka blinks: a few redrawn frames every few seconds.
        busy |= (cx.now % 3.7) < 0.16 && matches!(self.nav.top(), Route::Map | Route::Level);
        busy
    }

    fn view(&self) -> Element<Msg> {
        crate::views::view(self)
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx) {
        let lang = self.lang;
        self.now = cx.now;
        match msg {
            Msg::Back => {
                if !matches!(self.overlay, Overlay::None) {
                    self.overlay = Overlay::None;
                    return;
                }
                if *self.nav.top() == Route::Level {
                    self.session = None;
                }
                if !self.nav.pop() {
                    cx.quit();
                }
            }
            Msg::MapMove(d) => {
                let next = (self.map_sel as i8 + d).clamp(0, 2) as usize;
                if next != self.map_sel {
                    self.map_from = self.map_sel;
                    self.map_sel = next;
                    self.map_moved_at = cx.now;
                }
            }
            Msg::MapEnter => {
                let route = [Route::Journey, Route::Museum, Route::Workshop][self.map_sel].clone();
                self.nav.push(route);
                self.play_sfx(GameSfx::Open);
            }
            Msg::OpenSettings => self.nav.push(Route::Settings),
            Msg::JourneyTab(t) => self.journey_tab = t,
            Msg::OpenLevel(i) => {
                if self.unlocked(i) {
                    self.open_level(i);
                } else {
                    self.show(ui(lang, "journey.locked"));
                }
            }
            Msg::OpenBackpack => self.nav.push(Route::Backpack),
            Msg::MuseumTab(t) => self.museum_tab = t,
            Msg::OpenExhibit(i) => {
                self.exhibit = i;
                self.step = 0;
                self.step_from = 0;
                self.step_at = f64::NEG_INFINITY;
                self.nav.push(Route::Exhibit);
                self.play_sfx(GameSfx::Open);
            }
            Msg::HoleAdjust(i, d) => {
                if let Some(Session { play: Play::Holes(h), .. }) = &mut self.session {
                    if !h.solved {
                        h.adjust(i, d);
                    }
                }
            }
            Msg::Run => self.run(cx),
            Msg::Try => self.try_machine(cx),
            Msg::Card(c) => self.card(c, cx),
            Msg::Undo => {
                if let Some(Session { play: Play::Proof(p), .. }) = &mut self.session {
                    if p.undo() {
                        self.say = Say { text: ui(lang, "proof.undone").into(), mood: crate::art::Mood::Idle, lean: None };
                        cx.play(Sfx::Back);
                    }
                }
            }
            Msg::Details => self.overlay = Overlay::Details,
            Msg::Hint => {
                if let Some(s) = &mut self.session {
                    if !s.solved() {
                        let h = s.hint().to_string();
                        self.overlay = Overlay::Hint { index: s.hints, text: h };
                    }
                }
            }
            Msg::CloseOverlay => self.overlay = Overlay::None,
            Msg::NextLevel => {
                let next = self.level_index + 1;
                if next < content().journey.levels.len() && self.unlocked(next) {
                    self.open_level(next);
                } else {
                    self.overlay = Overlay::None;
                    self.session = None;
                    self.nav.pop();
                }
            }
            Msg::Replay => self.open_level(self.level_index),
            Msg::Step(d) => {
                let Some(ex) = content().museum.exhibits.get(self.exhibit) else { return };
                let max = ex.steps.len();
                let next = (self.step as i64 + d as i64).clamp(0, max as i64) as usize;
                if next != self.step {
                    self.step_from = self.step;
                    self.step_at = cx.now;
                    self.step = next;
                    if next == max {
                        self.fx.add(FxKind::Stamp, cx.now);
                        self.play_sfx(GameSfx::Solved);
                        if self.save.seen.insert(ex.id.clone()) {
                            self.persist();
                        }
                    } else {
                        self.fx.add(FxKind::Gears, cx.now);
                        if d > 0 {
                            self.play_sfx(GameSfx::Step);
                        } else {
                            cx.play(Sfx::Back);
                        }
                    }
                }
            }
            Msg::NewProject => {
                let n = self.save.projects.len();
                self.save.projects.push(Project::new(n % PRESETS.len()));
                self.project = n;
                self.persist();
                self.nav.push(Route::Project(n));
            }
            Msg::OpenProject(i) => {
                self.project = i;
                self.nav.push(Route::Project(i));
            }
            Msg::Preset(d) => self.edit_project(|p| p.set_preset((p.preset as i64 + d as i64).rem_euclid(PRESETS.len() as i64) as usize)),
            Msg::Count(d) => self.edit_project(|p| p.set_count((p.count as i64 + d as i64).max(2) as usize)),
            Msg::Rule(v, d) => self.edit_project(|p| {
                p.rules[v] = (p.rules[v] as i64 + d as i64).rem_euclid(p.count as i64) as usize;
                p.proof.clear();
            }),
            Msg::Prop(d) => self.edit_project(|p| {
                let i = Property::ALL.iter().position(|q| *q == p.property).unwrap_or(0);
                p.property = Property::ALL[(i as i64 + d as i64).rem_euclid(Property::ALL.len() as i64) as usize];
                p.proof.clear();
            }),
            Msg::WCard(c) => {
                let Some(p) = self.save.projects.get(self.project) else { return };
                if p.outcome() == Outcome::Proved {
                    return;
                }
                let mut cards = p.proof.clone();
                cards.push(Card::ALL[c]);
                match p.outcome_of(&cards) {
                    Outcome::Refused(_, _) => {
                        self.fx.add(FxKind::Smoke, cx.now);
                        self.play_sfx(GameSfx::Refuse);
                        self.show(ui(lang, "workshop.refused"));
                    }
                    Outcome::Proved => {
                        self.edit_project(|p| p.proof = cards);
                        self.fx.add(FxKind::Stamp, cx.now);
                        self.fx.add(FxKind::Confetti, cx.now);
                        self.play_sfx(GameSfx::Solved);
                    }
                    Outcome::Open(_) => {
                        self.edit_project(|p| p.proof = cards);
                        self.fx.add(FxKind::Gears, cx.now);
                        self.play_sfx(GameSfx::Step);
                    }
                }
            }
            Msg::WUndo => self.edit_project(|p| {
                p.proof.pop();
            }),
            Msg::Export => self.export(),
            Msg::Rename(v) => {
                let Some(p) = self.save.projects.get(self.project) else { return };
                let current = p.name(v, lang);
                let keyboard = Keyboard::new(ui(lang, "workshop.rename"), current).max_len(12);
                self.overlay = Overlay::Rename { value: v, keyboard };
            }
            Msg::Kb(m) => {
                let Overlay::Rename { value, keyboard } = &mut self.overlay else { return };
                let value = *value;
                match keyboard.update(m) {
                    Some(KeyboardEvent::Submit(text)) => {
                        self.overlay = Overlay::None;
                        let text = text.trim().to_string();
                        let Some(p) = self.save.projects.get(self.project) else { return };
                        let ident = crate::workshop::lean_ident(&text, value);
                        let taken = (0..p.count).any(|o| o != value && p.ident(o) == ident);
                        if text.is_empty() || taken {
                            self.show(ui(lang, "workshop.name_taken"));
                        } else {
                            self.edit_project(|p| p.names[value] = Some(text));
                        }
                    }
                    Some(KeyboardEvent::Cancel) => self.overlay = Overlay::None,
                    None => {}
                }
            }
            Msg::DeleteAsk => self.overlay = Overlay::ConfirmDelete,
            Msg::DeleteConfirm => {
                self.overlay = Overlay::None;
                if self.project < self.save.projects.len() {
                    self.save.projects.remove(self.project);
                    self.persist();
                }
                self.nav.pop();
            }
            Msg::ToggleSounds => {
                self.save.settings.sounds = !self.save.settings.sounds;
                self.persist();
            }
            Msg::ToggleMotion => {
                self.save.settings.motion = !self.save.settings.motion;
                self.fx.motion = self.save.settings.motion;
                self.persist();
            }
            Msg::ToggleRaw => {
                self.save.settings.lean_raw = !self.save.settings.lean_raw;
                self.persist();
            }
            Msg::ResetAsk => self.overlay = Overlay::ConfirmReset,
            Msg::ResetConfirm => {
                self.overlay = Overlay::None;
                let settings = self.save.settings.clone();
                let projects = std::mem::take(&mut self.save.projects);
                self.save = Save { settings, projects, ..Save::default() };
                self.persist();
                self.show(ui(lang, "settings.reset_done"));
            }
        }
    }
}
