//! The `agents` block of a feature file: what an agent can do with the feature today, or why it is nothing for one.
//!
//! ```yaml
//! agents:
//!   area: can
//!   can: Turn frames into messages and signals by a DBC file, chosen signals as lanes.
//!   reach: [session.can.dbc, session.can.attach_dbc]
//!   lacks: It reads no ARXML file.
//!   words: [J1939, signal, dbc]
//! ```
//!
//! An entry of `reach` is one of the forms of [`Reach`]; `session.analyses.start#Filter` names a variant.
//! `inside: REASON` stands in place of all of these for a feature no agent could use, or that another one tells.
#![expect(
    clippy::let_underscore_must_use,
    reason = "fmt::Write into a String cannot fail"
)]

use crate::{Status, yaml};
use std::fmt::Write as _;

/// The keys of the block, in the order a file writes them
pub const KEYS: [&str; 6] = ["area", "can", "reach", "lacks", "words", "inside"];

/// The `reach` of what only a person's hand can do in the window
const WINDOW: &str = "window";

/// What a feature file says to agents
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Agents {
    /// Something an agent can do, or can tell the person to do
    Can(Ability),
    /// Nothing for an agent; the reason
    Inside(String),
}

/// One thing the app can do today, in the words of who uses it
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ability {
    /// The area of the guide it is listed under, such as `can`; not the feature's own area
    pub area: String,
    /// One sentence that is true today and starts with a verb
    pub can: String,
    /// How it is reached, as written; [`Reach::parse`] reads an entry
    pub reach: Vec<String>,
    /// One sentence on a part an agent would otherwise take for granted
    pub lacks: Option<String>,
    /// Other words a person may use for it
    pub words: Vec<String>,
}

/// One way to reach an ability
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reach {
    /// A command of the app or a prefix of commands, of two levels or more: `session.can.dbc`
    Command {
        /// The command or prefix, without the variant
        path: String,
        /// The variant or kind of the command that does it, written after a `#`: `session.analyses.start#Filter`
        variant: Option<String>,
    },
    /// A call of the command line: the program and what follows, `scopewright export`
    Call(String),
    /// Only a person's hand in the window does it
    Window,
}

impl Reach {
    /// Reads an entry of `reach`; None when it has none of the forms, as a prefix of one level (`data`) has not
    pub fn parse(s: &str) -> Option<Self> {
        let name = |p: &str, extra: &[char]| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || extra.contains(&c))
        };
        if s == WINDOW {
            return Some(Self::Window);
        }
        if let Some((program, rest)) = s.split_once(' ') {
            return (name(program, &['-']) && !rest.trim().is_empty())
                .then(|| Self::Call(s.to_owned()));
        }
        let (path, variant) = match s.split_once('#') {
            Some((p, v)) => (p, Some(v)),
            None => (s, None),
        };
        let levels = path.split('.').filter(|l| name(l, &[])).count();
        (levels >= 2
            && levels == path.split('.').count()
            && variant.is_none_or(|v| name(v, &['-', '.'])))
        .then(|| Self::Command {
            path: path.to_owned(),
            variant: variant.map(str::to_owned),
        })
    }
}

impl Agents {
    /// Writes the block at the end of a front matter
    pub(crate) fn render(&self, s: &mut String) {
        s.push_str("agents:\n");
        match self {
            Self::Inside(reason) => {
                let _ = writeln!(s, "  inside: {}", yaml::scalar(reason));
            }
            Self::Can(a) => {
                let _ = writeln!(s, "  area: {}", yaml::scalar(&a.area));
                let _ = writeln!(s, "  can: {}", yaml::scalar(&a.can));
                let _ = writeln!(s, "  reach: {}", yaml::flow_list(&a.reach));
                if let Some(l) = &a.lacks {
                    let _ = writeln!(s, "  lacks: {}", yaml::scalar(l));
                }
                if !a.words.is_empty() {
                    let _ = writeln!(s, "  words: {}", yaml::flow_list(&a.words));
                }
            }
        }
    }
}

/// Whether a feature of a status has an `agents` block
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placing {
    /// It works at least in part: the block says what works today
    Needed,
    /// Nothing of it works: a block would tell an agent of something that is not there
    Refused,
    /// The status does not say whether a part works
    Free,
}

impl Status {
    /// Whether a feature of this status has an `agents` block
    pub const fn agents(self) -> Placing {
        match self {
            Self::Done | Self::Testing | Self::Wip | Self::Bug => Placing::Needed,
            Self::Planned | Self::Idea | Self::Dropped => Placing::Refused,
            Self::Blocked | Self::Stub | Self::Check => Placing::Free,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reach_forms() {
        let command = |path: &str, variant: Option<&str>| {
            Some(Reach::Command {
                path: path.to_owned(),
                variant: variant.map(str::to_owned),
            })
        };
        assert_eq!(Reach::parse("session.can"), command("session.can", None));
        assert_eq!(
            Reach::parse("session.analyses.start#Filter"),
            command("session.analyses.start", Some("Filter"))
        );
        assert_eq!(
            Reach::parse("layouts.open_widget#can-bus"),
            command("layouts.open_widget", Some("can-bus"))
        );
        assert_eq!(
            Reach::parse("scopewright export --format arrow"),
            Some(Reach::Call("scopewright export --format arrow".to_owned()))
        );
        assert_eq!(Reach::parse("window"), Some(Reach::Window));
        for bad in [
            "",
            "data",
            "data.",
            ".data",
            "a..b",
            "a.b#",
            "a.b#C#D",
            "data#Filter",
            "session.analyses.start (Filter)",
            "scopewright ",
        ] {
            assert_eq!(Reach::parse(bad), None, "{bad:?}");
        }
    }
}
