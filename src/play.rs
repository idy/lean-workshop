//! Playing a Journey level, without drawing: the rules a level follows, kept
//! apart from the screen so tests can play every level.
//!
//! Levels with holes look up Lean's verdict for the chosen combination in
//! data/lean.json; proof levels walk the state graph Lean explored.

use crate::content::{content, Edge, Kind, Level, LevelData, Node, VariantResult};

/// The index of a combination of hole options in Lean's data: hole 0 changes fastest.
pub fn variant_index(choice: &[usize], sizes: &[usize]) -> usize {
    let mut index = 0;
    let mut stride = 1;
    for (c, n) in choice.iter().zip(sizes) {
        index += c * stride;
        stride *= n;
    }
    index
}

/// What a Lean run of a holes level found.
#[derive(Clone, Debug)]
pub struct Run {
    pub result: &'static VariantResult,
}

impl Run {
    pub fn passes(&self) -> bool {
        self.result.passes()
    }
}

/// A level with holes: rule cards, a missing piece, or a counterexample.
#[derive(Clone, Debug)]
pub struct Holes {
    pub level: &'static Level,
    sizes: &'static [usize],
    variants: &'static [VariantResult],
    pub choice: Vec<Option<usize>>,
    /// Lean runs so far.
    pub runs: u32,
    pub last: Option<Run>,
    pub solved: bool,
}

impl Holes {
    fn new(level: &'static Level, sizes: &'static [usize], variants: &'static [VariantResult]) -> Holes {
        let choice = level.holes.iter().map(|h| usize::try_from(h.start).ok()).collect();
        Holes { level, sizes, variants, choice, runs: 0, last: None, solved: false }
    }

    /// Moves hole `i` to its next (`d` = 1) or previous (-1) option.
    pub fn adjust(&mut self, i: usize, d: i8) {
        let Some(n) = self.sizes.get(i).copied() else { return };
        let next = match self.choice[i] {
            None if d >= 0 => 0,
            None => n - 1,
            Some(c) => (c as i64 + d as i64).rem_euclid(n as i64) as usize,
        };
        self.choice[i] = Some(next);
    }

    pub fn option(&self, i: usize) -> Option<&'static str> {
        self.choice[i].map(|c| self.level.holes[i].options[c].as_str())
    }

    pub fn complete(&self) -> Option<Vec<usize>> {
        self.choice.iter().copied().collect()
    }

    /// Asks Lean (its saved answers) about the current choice; None while a hole is empty.
    pub fn run(&mut self) -> Option<&Run> {
        let choice = self.complete()?;
        let result = &self.variants[variant_index(&choice, self.sizes)];
        self.runs += 1;
        if result.passes() {
            self.solved = true;
        }
        let _ = choice;
        self.last = Some(Run { result });
        self.last.as_ref()
    }

}

/// What a proof card did.
#[derive(Clone, Debug, PartialEq)]
pub enum Applied {
    /// Lean accepted it: the goals before and after.
    Moved { before: usize, after: usize },
    Solved,
    Refused(String),
    /// The exploration stopped here: too many steps.
    TooDeep,
}

#[derive(Clone, Debug)]
pub struct Proof {
    pub level: &'static Level,
    nodes: &'static [Node],
    /// The states visited: the start, then one per accepted card.
    pub path: Vec<usize>,
    /// The cards accepted, one per step.
    pub steps: Vec<usize>,
    /// The last refused card and Lean's message.
    pub refused: Option<(usize, String)>,
    pub solved: bool,
    pub shortest: u32,
}

impl Proof {
    fn new(level: &'static Level, nodes: &'static [Node]) -> Proof {
        Proof {
            level,
            nodes,
            path: vec![0],
            steps: Vec::new(),
            refused: None,
            solved: false,
            shortest: shortest(nodes).unwrap_or(u32::MAX),
        }
    }

    pub fn node(&self) -> &'static Node {
        &self.nodes[*self.path.last().unwrap_or(&0)]
    }

    pub fn goals(&self) -> &'static [String] {
        &self.node().goals
    }

    pub fn apply(&mut self, card: usize) -> Applied {
        if self.solved {
            return Applied::Solved;
        }
        let node = self.node();
        let Some(edge) = node.edges.get(card) else {
            self.refused = Some((card, String::new()));
            return Applied::TooDeep;
        };
        match edge {
            Edge::Error { error } => {
                self.refused = Some((card, error.clone()));
                Applied::Refused(error.clone())
            }
            Edge::To { to } => {
                let before = node.goals.len();
                self.refused = None;
                self.path.push(*to);
                self.steps.push(card);
                let after = self.nodes[*to].goals.len();
                if after == 0 {
                    self.solved = true;
                    Applied::Solved
                } else {
                    Applied::Moved { before, after }
                }
            }
        }
    }

    /// Takes back the last step; false at the start.
    pub fn undo(&mut self) -> bool {
        if self.solved || self.steps.is_empty() {
            return false;
        }
        self.path.pop();
        self.steps.pop();
        self.refused = None;
        true
    }

    #[cfg(test)]
    /// The shortest finishing sequence of cards from the current state, for the autopilot and hints.
    pub fn solution(&self) -> Option<Vec<usize>> {
        let start = *self.path.last()?;
        let mut prev: Vec<Option<(usize, usize)>> = vec![None; self.nodes.len()];
        let mut seen = vec![false; self.nodes.len()];
        seen[start] = true;
        let mut queue = std::collections::VecDeque::from([start]);
        while let Some(n) = queue.pop_front() {
            if self.nodes[n].goals.is_empty() {
                let mut cards = Vec::new();
                let mut at = n;
                while let Some((from, card)) = prev[at] {
                    cards.push(card);
                    at = from;
                }
                cards.reverse();
                return Some(cards);
            }
            for (card, e) in self.nodes[n].edges.iter().enumerate() {
                if let Edge::To { to } = e {
                    if !seen[*to] {
                        seen[*to] = true;
                        prev[*to] = Some((n, card));
                        queue.push_back(*to);
                    }
                }
            }
        }
        None
    }
}

/// The fewest cards that finish the proof from the start.
pub fn shortest(nodes: &[Node]) -> Option<u32> {
    let mut dist = vec![u32::MAX; nodes.len()];
    dist[0] = 0;
    let mut queue = std::collections::VecDeque::from([0usize]);
    while let Some(n) = queue.pop_front() {
        if nodes[n].goals.is_empty() {
            return Some(dist[n]);
        }
        for e in &nodes[n].edges {
            if let Edge::To { to } = e {
                if dist[*to] == u32::MAX {
                    dist[*to] = dist[n] + 1;
                    queue.push_back(*to);
                }
            }
        }
    }
    None
}

#[derive(Clone, Debug)]
pub enum Play {
    Holes(Holes),
    Proof(Proof),
}

/// A level being played, with what applies to every kind.
#[derive(Clone, Debug)]
pub struct Session {
    pub play: Play,
    pub hints: u8,
}

impl Session {
    pub fn start(level: &'static Level) -> Option<Session> {
        let data = content().lean.levels.get(&level.id)?;
        let play = match (level.kind, data) {
            (Kind::Proof, LevelData::Graph { nodes }) => Play::Proof(Proof::new(level, nodes)),
            (Kind::Rules | Kind::Fill | Kind::Counter, LevelData::Variants { sizes, variants }) => {
                Play::Holes(Holes::new(level, sizes, variants))
            }
            _ => return None,
        };
        Some(Session { play, hints: 0 })
    }

    pub fn level(&self) -> &'static Level {
        match &self.play {
            Play::Holes(h) => h.level,
            Play::Proof(p) => p.level,
        }
    }

    pub fn solved(&self) -> bool {
        match &self.play {
            Play::Holes(h) => h.solved,
            Play::Proof(p) => p.solved,
        }
    }

    /// Steps (proofs) or Lean runs (holes) used.
    pub fn effort(&self) -> u32 {
        match &self.play {
            Play::Holes(h) => h.runs,
            Play::Proof(p) => p.steps.len() as u32,
        }
    }

    /// One star for solving, one for doing it within par, one for needing no hints.
    pub fn stars(&self) -> u8 {
        if !self.solved() {
            return 0;
        }
        let level = self.level();
        let par = match &self.play {
            Play::Holes(_) => level.par,
            Play::Proof(p) => level.par.max(p.shortest),
        };
        1 + u8::from(self.effort() <= par) + u8::from(self.hints == 0)
    }

    pub fn hint(&mut self) -> &'static str {
        let hints = &self.level().hints;
        let i = (self.hints as usize).min(hints.len().saturating_sub(1));
        self.hints = (self.hints + 1).min(hints.len() as u8);
        hints.get(i).map_or("", |h| h.get(crate::lang()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_puts_hole_zero_fastest() {
        assert_eq!(variant_index(&[1, 0], &[2, 2]), 1);
        assert_eq!(variant_index(&[0, 1], &[2, 2]), 2);
        assert_eq!(variant_index(&[1, 2, 3, 0], &[4, 4, 4, 4]), 57);
    }

    /// Every level can be finished, and the autopilot finishes it with three stars.
    #[test]
    fn the_autopilot_clears_every_level_with_three_stars() {
        for level in &content().journey.levels {
            let mut s = Session::start(level).unwrap_or_else(|| panic!("{} has no Lean data", level.id));
            assert!(!s.solved(), "{} starts solved", level.id);
            match &mut s.play {
                Play::Holes(h) => {
                    let answer = h
                        .variants
                        .iter()
                        .position(VariantResult::passes)
                        .unwrap_or_else(|| panic!("{} has no answer", level.id));
                    let mut rest = answer;
                    for (i, n) in h.sizes.iter().enumerate() {
                        h.choice[i] = Some(rest % n);
                        rest /= n;
                    }
                    assert!(h.run().is_some_and(Run::passes), "{}", level.id);
                }
                Play::Proof(p) => {
                    let cards = p.solution().unwrap_or_else(|| panic!("{} cannot be proved", level.id));
                    assert_eq!(cards.len() as u32, p.shortest);
                    for c in cards {
                        assert!(!matches!(p.apply(c), Applied::Refused(_) | Applied::TooDeep), "{}", level.id);
                    }
                }
            }
            assert!(s.solved(), "{} not solved", level.id);
            assert_eq!(s.stars(), 3, "{}", level.id);
        }
    }

    #[test]
    fn levels_start_broken_and_par_is_reachable() {
        for level in &content().journey.levels {
            let mut s = Session::start(level).unwrap();
            match &mut s.play {
                Play::Holes(h) => {
                    if let Some(choice) = h.complete() {
                        assert!(!h.variants[variant_index(&choice, h.sizes)].passes(), "{} starts right", level.id);
                    }
                    // Par counts Lean runs: at least one is always needed.
                    assert!(level.par >= 1, "{}", level.id);
                }
                Play::Proof(p) => assert!(
                    level.par >= p.shortest,
                    "{}: par {} is below the shortest proof {}",
                    level.id,
                    level.par,
                    p.shortest
                ),
            }
        }
    }

    #[test]
    fn refusals_and_undo() {
        let level = content().level("lamp-hood").unwrap();
        let mut s = Session::start(level).unwrap();
        let Play::Proof(p) = &mut s.play else { panic!() };
        let rfl = level.cards.iter().position(|c| c == "rfl").unwrap();
        let cases = level.cards.iter().position(|c| c == "cases b").unwrap();
        assert!(matches!(p.apply(rfl), Applied::Refused(_)));
        assert_eq!(p.apply(cases), Applied::Moved { before: 1, after: 2 });
        assert!(p.goals()[0].starts_with("case false"));
        assert!(p.undo());
        assert_eq!(p.goals().len(), 1);
        assert!(!p.undo());
    }
}
