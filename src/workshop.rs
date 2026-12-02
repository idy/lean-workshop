//! The Workshop: the player's own type, a function on it, a property and a
//! proof, checked on the handheld by a small checker and exported as Lean.
//!
//! The checker only knows finite types. It plays `cases`, `rfl`, `decide` and
//! `all_goals` the way Lean does on these goals. `agreement_cases` writes random
//! projects with the checker's verdicts, and `scripts/workshop-agree.py` (run in
//! CI) compiles each with real Lean and fails on any disagreement.

use crate::content::Lang;
use serde::{Deserialize, Serialize};

pub struct Preset {
    pub type_name: &'static str,
    pub en: &'static str,
    pub zh: &'static str,
    /// (Lean name, English, Chinese)
    pub values: &'static [(&'static str, &'static str, &'static str)],
}

pub const PRESETS: [Preset; 5] = [
    Preset {
        type_name: "Light",
        en: "Traffic light",
        zh: "红绿灯",
        values: &[("red", "red", "红"), ("yellow", "yellow", "黄"), ("green", "green", "绿")],
    },
    Preset {
        type_name: "Season",
        en: "Seasons",
        zh: "四季",
        values: &[("spring", "spring", "春"), ("summer", "summer", "夏"), ("autumn", "autumn", "秋"), ("winter", "winter", "冬")],
    },
    Preset { type_name: "Coin", en: "Coin", zh: "硬币", values: &[("heads", "heads", "正面"), ("tails", "tails", "反面")] },
    Preset {
        type_name: "Die",
        en: "Die",
        zh: "骰子",
        values: &[
            ("one", "one", "一"),
            ("two", "two", "二"),
            ("three", "three", "三"),
            ("four", "four", "四"),
            ("five", "five", "五"),
            ("six", "six", "六"),
        ],
    },
    Preset {
        type_name: "Mood",
        en: "Moods",
        zh: "心情",
        values: &[("happy", "happy", "开心"), ("calm", "calm", "平静"), ("grumpy", "grumpy", "生气"), ("sleepy", "sleepy", "犯困")],
    },
];

/// A property of `next`, for every x.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Property {
    /// next applied k times gives x back.
    Returns(u8),
    /// next never leaves x where it is: next x ≠ x.
    Moves,
}

impl Property {
    pub const ALL: [Property; 7] = [
        Property::Returns(1),
        Property::Returns(2),
        Property::Returns(3),
        Property::Returns(4),
        Property::Returns(5),
        Property::Returns(6),
        Property::Moves,
    ];

    fn nested(k: u8, x: &str) -> String {
        let mut s = x.to_string();
        for _ in 0..k {
            s = format!("next ({s})");
        }
        // next (x) reads better as next x.
        s.replace(&format!("({x})"), x)
    }

    /// The property as Lean states it of `x`.
    pub fn lean(self, x: &str) -> String {
        match self {
            Property::Returns(k) => format!("{} = {x}", Property::nested(k, x)),
            Property::Moves => format!("next {x} ≠ {x}"),
        }
    }

    pub fn describe(self, lang: Lang) -> String {
        match (self, lang) {
            (Property::Returns(1), Lang::En) => "next changes nothing".into(),
            (Property::Returns(1), Lang::Zh) => "next 什么都不改变".into(),
            (Property::Returns(k), Lang::En) => format!("{k} times next brings x back"),
            (Property::Returns(k), Lang::Zh) => format!("next 做 {k} 次，回到原样"),
            (Property::Moves, Lang::En) => "next never stays put".into(),
            (Property::Moves, Lang::Zh) => "next 从不原地不动".into(),
        }
    }
}

/// A tactic card in the Workshop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Card {
    Cases,
    Rfl,
    Decide,
    AllRfl,
    AllDecide,
}

impl Card {
    pub const ALL: [Card; 5] = [Card::Cases, Card::Rfl, Card::Decide, Card::AllRfl, Card::AllDecide];

    pub fn lean(self) -> &'static str {
        match self {
            Card::Cases => "cases x",
            Card::Rfl => "rfl",
            Card::Decide => "decide",
            Card::AllRfl => "all_goals rfl",
            Card::AllDecide => "all_goals decide",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub preset: usize,
    /// How many of the preset's values the type has.
    pub count: usize,
    /// The player's own names for the values, where they renamed them.
    pub names: Vec<Option<String>>,
    /// next's answer for each value.
    pub rules: Vec<usize>,
    pub property: Property,
    pub proof: Vec<Card>,
}

impl Default for Project {
    fn default() -> Project {
        Project::new(0)
    }
}

/// A goal of the checker: the statement for the variable x, or for one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    General,
    Case(usize),
}

/// Why the checker refused a card, close to what Lean says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NoGoals,
    /// `cases x` when x was already split.
    UnknownX,
    /// rfl: the sides differ, or the goal is not an equation.
    RflFails,
    /// decide on a goal with the variable x in it.
    FreeVariable,
    /// decide computed the statement and it is false.
    DecideFalse,
}

/// Where a proof stands after its cards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The goals still open.
    Open(Vec<Goal>),
    Proved,
    /// The card at this index was refused.
    Refused(usize, Refusal),
}

impl Project {
    pub fn new(preset: usize) -> Project {
        let p = &PRESETS[preset % PRESETS.len()];
        let count = p.values.len().min(3);
        // A rotation to start from: a working machine, and a property to discover.
        let rules = (0..count).map(|i| (i + 1) % count).collect();
        Project { preset: preset % PRESETS.len(), count, names: vec![None; count], rules, property: Property::Returns(2), proof: Vec::new() }
    }

    pub fn preset(&self) -> &'static Preset {
        &PRESETS[self.preset % PRESETS.len()]
    }

    /// Keeps the project consistent after a change of preset or count.
    pub fn normalize(&mut self) {
        let max = self.preset().values.len();
        self.count = self.count.clamp(2, max);
        self.names.resize(self.count, None);
        self.rules.resize(self.count, 0);
        for r in &mut self.rules {
            if *r >= self.count {
                *r = 0;
            }
        }
    }

    pub fn set_preset(&mut self, preset: usize) {
        let property = self.property;
        *self = Project::new(preset);
        self.property = property;
    }

    pub fn set_count(&mut self, count: usize) {
        let max = self.preset().values.len();
        let count = count.clamp(2, max);
        self.count = count;
        self.names.resize(count, None);
        self.rules = (0..count).map(|i| (i + 1) % count).collect();
        self.proof.clear();
    }

    pub fn name(&self, v: usize, lang: Lang) -> String {
        if let Some(Some(n)) = self.names.get(v) {
            return n.clone();
        }
        let (_, en, zh) = self.preset().values[v];
        match lang {
            Lang::En => en.into(),
            Lang::Zh => zh.into(),
        }
    }

    /// The value's Lean name: the preset's, or the player's own name when they gave one.
    pub fn ident(&self, v: usize) -> String {
        match self.names.get(v) {
            Some(Some(n)) => lean_ident(n, v),
            _ => self.preset().values[v].0.to_string(),
        }
    }

    pub fn type_name(&self) -> &'static str {
        self.preset().type_name
    }

    pub fn apply(&self, v: usize) -> usize {
        self.rules[v]
    }

    pub fn holds_at(&self, v: usize) -> bool {
        match self.property {
            Property::Returns(k) => (0..k).fold(v, |x, _| self.apply(x)) == v,
            Property::Moves => self.apply(v) != v,
        }
    }

    /// The first value the property fails for.
    pub fn counterexample(&self) -> Option<usize> {
        (0..self.count).find(|&v| !self.holds_at(v))
    }

    /// Plays the proof's cards from the start.
    pub fn outcome(&self) -> Outcome {
        self.outcome_of(&self.proof)
    }

    pub fn outcome_of(&self, cards: &[Card]) -> Outcome {
        let mut goals = vec![Goal::General];
        for (i, &card) in cards.iter().enumerate() {
            match self.step(&goals, card) {
                Ok(left) => goals = left,
                Err(r) => return Outcome::Refused(i, r),
            }
        }
        if goals.is_empty() {
            Outcome::Proved
        } else {
            Outcome::Open(goals)
        }
    }

    /// One tactic on the main goal (or all goals), as Lean would run it.
    pub fn step(&self, goals: &[Goal], card: Card) -> Result<Vec<Goal>, Refusal> {
        let close = |g: Goal, decide: bool| -> Result<(), Refusal> {
            match (g, decide, self.property) {
                (Goal::General, true, _) => Err(Refusal::FreeVariable),
                (Goal::General, false, _) => Err(Refusal::RflFails),
                (Goal::Case(_), false, Property::Moves) => Err(Refusal::RflFails),
                (Goal::Case(v), false, _) => self.holds_at(v).then_some(()).ok_or(Refusal::RflFails),
                (Goal::Case(v), true, _) => self.holds_at(v).then_some(()).ok_or(Refusal::DecideFalse),
            }
        };
        match card {
            Card::Cases => match goals.first() {
                None => Err(Refusal::NoGoals),
                Some(Goal::General) => {
                    let mut out: Vec<Goal> = (0..self.count).map(Goal::Case).collect();
                    out.extend_from_slice(&goals[1..]);
                    Ok(out)
                }
                Some(Goal::Case(_)) => Err(Refusal::UnknownX),
            },
            Card::Rfl | Card::Decide => {
                let Some(&g) = goals.first() else { return Err(Refusal::NoGoals) };
                close(g, card == Card::Decide)?;
                Ok(goals[1..].to_vec())
            }
            Card::AllRfl | Card::AllDecide => {
                for &g in goals {
                    close(g, card == Card::AllDecide)?;
                }
                Ok(Vec::new())
            }
        }
    }

    /// A goal as Lean would print it.
    pub fn goal_text(&self, g: Goal) -> String {
        match g {
            Goal::General => format!("x : {}\n⊢ {}", self.type_name(), self.property.lean("x")),
            Goal::Case(v) => {
                let value = format!("{}.{}", self.type_name(), self.ident(v));
                format!("case {}\n⊢ {}", self.ident(v), self.property.lean(&value))
            }
        }
    }

    /// The type and the function, in Lean.
    pub fn lean_definitions(&self) -> String {
        let t = self.type_name();
        let values: Vec<String> = (0..self.count).map(|v| self.ident(v)).collect();
        // Constructors on lines of at most 34 characters, the code panel's width.
        let mut rows: Vec<String> = vec![String::new()];
        for v in &values {
            let piece = format!("| {v}");
            let row = rows.last_mut().unwrap();
            if !row.is_empty() && 2 + row.chars().count() + 1 + piece.chars().count() > 34 {
                rows.push(piece);
            } else {
                if !row.is_empty() {
                    row.push(' ');
                }
                row.push_str(&piece);
            }
        }
        let rows: String = rows.iter().map(|r| format!("  {r}\n")).collect();
        let mut s = format!("inductive {t} where\n{rows}  deriving DecidableEq, Repr\n\n");
        s += &format!("def next : {t} → {t}\n");
        let width = values.iter().map(|v| v.chars().count()).max().unwrap_or(0);
        for (v, name) in values.iter().enumerate() {
            let pad = " ".repeat(width - name.chars().count());
            s += &format!("  | .{name}{pad} => .{}\n", values[self.apply(v)]);
        }
        s
    }

    pub fn theorem_header(&self) -> String {
        format!("theorem my_rule (x : {}) :\n    {} := by", self.type_name(), self.property.lean("x"))
    }

    /// The whole project as a Lean file: the definitions, then the proof if it is finished,
    /// or the counterexample if the property is false, or the proof so far with `sorry`.
    pub fn export(&self, lang: Lang) -> String {
        let mut s = String::from("-- Made in Lean Workshop · 机关工坊\n");
        s += &format!("-- {}\n\n", self.property.describe(lang));
        s += &self.lean_definitions();
        s += "\n";
        let proof_lines: String = self.proof.iter().map(|c| format!("  {}\n", c.lean())).collect();
        match (self.outcome(), self.counterexample()) {
            (Outcome::Proved, _) => s += &format!("{}\n{proof_lines}", self.theorem_header()),
            (_, Some(v)) => {
                let value = format!("{}.{}", self.type_name(), self.ident(v));
                let negated = match self.property {
                    Property::Returns(k) => format!("{} ≠ {value}", Property::nested(k, &value)),
                    Property::Moves => format!("next {value} = {value}"),
                };
                s += &format!("-- The rule fails for {}:\nexample : {negated} := by\n  decide\n", self.ident(v));
            }
            _ => s += &format!("{}\n{proof_lines}  sorry\n", self.theorem_header()),
        }
        s
    }

    /// A file name for the export.
    pub fn file_name(&self, slot: usize) -> String {
        format!("{}-{}.lean", self.type_name().to_ascii_lowercase(), slot + 1)
    }
}

/// A Lean identifier for a value the player named: the name itself when it is a
/// plain identifier, otherwise the name in «» quotes, which Lean accepts for any text.
pub fn lean_ident(name: &str, v: usize) -> String {
    let name = name.trim();
    let plain = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    const KEYWORDS: [&str; 12] =
        ["fun", "def", "theorem", "by", "at", "in", "if", "then", "else", "do", "match", "with"];
    if name.is_empty() || name.contains(['«', '»']) {
        format!("v{}", v + 1)
    } else if plain && !KEYWORDS.contains(&name) {
        name.to_string()
    } else {
        format!("«{name}»")
    }
}

/// One random project and what the checker says about it, for comparing with Lean.
#[derive(Clone, Debug, Serialize)]
pub struct AgreementCase {
    /// Definitions and a theorem proved with the project's cards.
    pub proof: String,
    /// Whether the checker accepts the whole proof.
    pub proved: bool,
    /// Definitions and the counterexample's `example ... := by decide`, when there is one.
    pub counter: Option<String>,
}

/// `n` random projects from `seed`, with random rules, properties and card sequences.
pub fn agreement_cases(n: usize, seed: u64) -> Vec<AgreementCase> {
    let mut state = seed | 1;
    let mut next = |m: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % m as u64) as usize
    };
    (0..n)
        .map(|i| {
            let mut p = Project::new(next(PRESETS.len()));
            let max = p.preset().values.len();
            p.set_count(2 + next(max - 1));
            for v in 0..p.count {
                p.rules[v] = next(p.count);
            }
            // Often a rotation, so proofs succeed as well as fail.
            if next(2) == 0 {
                let shift = 1 + next(p.count - 1);
                p.rules = (0..p.count).map(|v| (v + shift) % p.count).collect();
            }
            p.property = Property::ALL[next(Property::ALL.len())];
            if next(4) == 0 {
                let v = next(p.count);
                p.names[v] = Some(["天蓝", "by", "zip", "2x"][next(4)].into());
            }
            let len = 1 + next(4);
            p.proof = (0..len).map(|_| Card::ALL[next(Card::ALL.len())]).collect();
            // A true property often gets the right proof, so both verdicts are well covered.
            if next(3) == 0 || (p.counterexample().is_none() && next(3) != 0) {
                p.proof = vec![Card::Cases, if next(2) == 0 { Card::AllRfl } else { Card::AllDecide }];
            }
            let defs = p.lean_definitions();
            let cards: String = p.proof.iter().map(|c| format!("  {}\n", c.lean())).collect();
            let proof = format!("namespace W{i}\n{defs}\n{}\n{cards}end W{i}\n", p.theorem_header());
            let counter = p.counterexample().map(|_| {
                let text = p.export(Lang::En);
                let ex = text.split("example").nth(1).unwrap_or("");
                format!("namespace C{i}\n{defs}\nexample{ex}end C{i}\n")
            });
            AgreementCase { proof, proved: p.outcome() == Outcome::Proved, counter }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agreement_cases_cover_both_verdicts() {
        let cases = agreement_cases(200, 7);
        let proved = cases.iter().filter(|c| c.proved).count();
        let counters = cases.iter().filter(|c| c.counter.is_some()).count();
        assert!(proved > 20 && proved < 180, "{proved} proved");
        assert!(counters > 20, "{counters} counterexamples");
    }

    fn light() -> Project {
        let mut p = Project::new(0);
        p.rules = vec![2, 0, 1];
        p
    }

    #[test]
    fn properties_are_checked_value_by_value() {
        let mut p = light();
        p.property = Property::Returns(3);
        assert_eq!(p.counterexample(), None);
        p.property = Property::Returns(2);
        assert_eq!(p.counterexample(), Some(0));
        p.property = Property::Moves;
        assert_eq!(p.counterexample(), None);
    }

    #[test]
    fn cards_play_like_lean() {
        let mut p = light();
        p.property = Property::Returns(3);
        assert_eq!(p.outcome_of(&[Card::Rfl]), Outcome::Refused(0, Refusal::RflFails));
        assert_eq!(p.outcome_of(&[Card::Decide]), Outcome::Refused(0, Refusal::FreeVariable));
        assert_eq!(p.outcome_of(&[Card::Cases, Card::Cases]), Outcome::Refused(1, Refusal::UnknownX));
        assert_eq!(p.outcome_of(&[Card::Cases, Card::Rfl]), Outcome::Open(vec![Goal::Case(1), Goal::Case(2)]));
        assert_eq!(p.outcome_of(&[Card::Cases, Card::AllRfl]), Outcome::Proved);
        assert_eq!(p.outcome_of(&[Card::Cases, Card::AllRfl, Card::Rfl]), Outcome::Refused(2, Refusal::NoGoals));
        // all_goals with nothing left does nothing, as in Lean.
        assert_eq!(p.outcome_of(&[Card::Cases, Card::AllRfl, Card::AllRfl]), Outcome::Proved);
        p.property = Property::Moves;
        assert_eq!(p.outcome_of(&[Card::Cases, Card::AllRfl]), Outcome::Refused(1, Refusal::RflFails));
        assert_eq!(p.outcome_of(&[Card::Cases, Card::AllDecide]), Outcome::Proved);
        p.property = Property::Returns(2);
        assert_eq!(p.outcome_of(&[Card::Cases, Card::Decide]), Outcome::Refused(1, Refusal::DecideFalse));
    }

    #[test]
    fn exports_read_like_lean() {
        let mut p = light();
        p.property = Property::Returns(3);
        p.proof = vec![Card::Cases, Card::AllRfl];
        let s = p.export(Lang::En);
        assert!(s.contains("inductive Light where\n  | red | yellow | green"), "{s}");
        assert!(s.contains("  | .red    => .green\n"), "{s}");
        assert!(s.contains("theorem my_rule (x : Light) :\n    next (next (next x)) = x := by\n  cases x\n  all_goals rfl"), "{s}");
        p.property = Property::Returns(2);
        assert!(p.export(Lang::En).contains("example : next (next Light.red) ≠ Light.red := by\n  decide"));
    }

    #[test]
    fn player_names_become_lean_names() {
        assert_eq!(lean_ident("blue", 0), "blue");
        assert_eq!(lean_ident("天蓝", 1), "«天蓝»");
        assert_eq!(lean_ident("by", 2), "«by»");
        assert_eq!(lean_ident("2x", 0), "«2x»");
        assert_eq!(lean_ident("", 3), "v4");
    }
}
