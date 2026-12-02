//! Lean's messages, told in words a child can follow. The original message
//! is always one button away; this only picks the friendly sentence.

use crate::content::{ui, Lang};

/// What kind of complaint a Lean message is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Complaint {
    /// rfl: the two sides are not the same.
    NotEqual,
    /// decide on a goal that still has a variable.
    FreeVariable,
    /// decide computed the statement: it is false.
    False,
    /// A name Lean does not know here.
    UnknownName,
    /// A value of the wrong type.
    WrongType,
    /// rw could not find the lemma's left side.
    NoMatch,
    /// unfold found nothing to open.
    NothingToUnfold,
    /// Nothing left to prove.
    NoGoals,
    /// The proof is not finished.
    Unsolved,
    /// The level does not go this deep.
    TooDeep,
    Other,
}

pub fn classify(msg: &str) -> Complaint {
    let m = msg;
    if m.is_empty() {
        Complaint::TooDeep
    } else if m.contains("must not contain free variables") || m.contains("contains free variables") {
        Complaint::FreeVariable
    } else if m.contains("proved that the proposition") && m.contains("is false") {
        Complaint::False
    } else if m.contains("Unknown identifier") || m.contains("Unknown constant") || m.contains("unknown identifier") {
        Complaint::UnknownName
    } else if m.contains("Type mismatch") || m.contains("type mismatch") {
        Complaint::WrongType
    } else if m.contains("Did not find an occurrence") || m.contains("did not find instance of the pattern") {
        Complaint::NoMatch
    } else if m.contains("failed to unfold") {
        Complaint::NothingToUnfold
    } else if m.contains("no goals") || m.contains("No goals") {
        Complaint::NoGoals
    } else if m.contains("unsolved goals") || m.contains("Unsolved goals") {
        Complaint::Unsolved
    } else if m.contains("rfl") || m.contains("definitionally equal") || m.contains("not a reflexive") {
        Complaint::NotEqual
    } else {
        Complaint::Other
    }
}

/// The first name in backquotes, as Lean quotes names: `b`, `Track.up`.
fn quoted(msg: &str) -> Option<&str> {
    let start = msg.find('`')? + 1;
    let len = msg[start..].find('`')?;
    Some(&msg[start..start + len])
}

/// One or two friendly sentences for a Lean message.
pub fn explain(lang: Lang, msg: &str) -> String {
    let key = match classify(msg) {
        Complaint::NotEqual => "explain.not_equal",
        Complaint::FreeVariable => "explain.free_variable",
        Complaint::False => "explain.false",
        Complaint::UnknownName => "explain.unknown_name",
        Complaint::WrongType => "explain.wrong_type",
        Complaint::NoMatch => "explain.no_match",
        Complaint::NothingToUnfold => "explain.no_unfold",
        Complaint::NoGoals => "explain.no_goals",
        Complaint::Unsolved => "explain.unsolved",
        Complaint::TooDeep => "explain.too_deep",
        Complaint::Other => "explain.other",
    };
    let name = quoted(msg).unwrap_or("?");
    ui(lang, key).replace("{name}", name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{content, Edge, LevelData};

    #[test]
    fn real_messages_get_their_complaint() {
        assert_eq!(classify("Tactic `rfl` failed: The left-hand side\n  press (press b)\nis not definitionally equal to the right-hand side\n  b"), Complaint::NotEqual);
        assert_eq!(classify("Expected type must not contain free variables\n  press (press b) = b"), Complaint::FreeVariable);
        assert_eq!(classify("Unknown identifier `b`"), Complaint::UnknownName);
        assert_eq!(quoted("Unknown constant `Track.up`\n\nNote: ..."), Some("Track.up"));
    }

    /// Every message Lean gave for the shipped levels gets a specific explanation.
    #[test]
    fn no_shipped_message_falls_through() {
        let mut messages = Vec::new();
        for data in content().lean.levels.values() {
            match data {
                LevelData::Variants { variants, .. } => {
                    for v in variants {
                        messages.extend(v.code.iter().cloned());
                        messages.extend(v.checks.iter().flatten().cloned());
                    }
                }
                LevelData::Graph { nodes } => {
                    for n in nodes {
                        for e in &n.edges {
                            if let Edge::Error { error } = e {
                                messages.push(error.clone());
                            }
                        }
                    }
                }
            }
        }
        assert!(!messages.is_empty());
        let other: Vec<&String> = messages.iter().filter(|m| classify(m) == Complaint::Other).collect();
        assert!(other.is_empty(), "no explanation for:\n{other:#?}");
    }
}
