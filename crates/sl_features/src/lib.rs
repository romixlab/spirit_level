//! A repo's feature tracker: one Markdown file per feature, `features/<area>/<ID>-<slug>.md`, with YAML front
//! matter ([`feature`]); its `agents` block says what an agent can do with the feature ([`agents`]).
//! `features/areas.toml` names the index's title and the areas in order ([`areas`]). The folder is read whole by
//! [`tracker`], and [`index`] renders the `FEATURES.md` generated from it.
//!
//! A repo that still keeps one `FEATURES.md` is read by [`legacy`]; [`convert`] turns it into the folder.

pub mod agents;
pub mod areas;
pub mod convert;
pub mod feature;
pub mod front;
pub mod index;
pub mod legacy;
pub mod tracker;
mod yaml;

pub use agents::{Ability, Agents, Placing, Reach};
pub use areas::{Area, Areas};
pub use feature::Feature;
pub use tracker::Tracker;

use std::fmt;

/// The folder of feature files, relative to the repo's root
pub const FOLDER: &str = "features";
/// The areas file, relative to the repo's root
pub const AREAS_FILE: &str = "features/areas.toml";
/// The generated index, relative to the repo's root
pub const INDEX_FILE: &str = "FEATURES.md";
/// The most words a summary has by default: one sentence an index line or a tooltip shows whole
pub const SUMMARY_WORDS_MAX: usize = 25;

/// Where a feature stands: a word in a feature file, an emoji in the index
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Status {
    /// Built and tested
    Done,
    /// Built, not yet tested where it matters (on hardware, by people)
    Testing,
    /// In progress; the text says what is missing
    Wip,
    /// Has known bugs
    Bug,
    /// Planned
    Planned,
    /// An idea, not yet planned
    Idea,
    /// Blocked; the text says on what
    Blocked,
    /// A command, type or API exists but does nothing yet
    Stub,
    /// Probably done or obsolete; needs a check before closing
    Check,
    /// Dropped or superseded
    Dropped,
}

impl Status {
    /// Every status, in the order of the index's legend
    pub const ALL: [Self; 10] = [
        Self::Done,
        Self::Testing,
        Self::Wip,
        Self::Bug,
        Self::Planned,
        Self::Idea,
        Self::Blocked,
        Self::Stub,
        Self::Check,
        Self::Dropped,
    ];

    /// The word a feature file writes
    pub const fn word(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Testing => "testing",
            Self::Wip => "wip",
            Self::Bug => "bug",
            Self::Planned => "planned",
            Self::Idea => "idea",
            Self::Blocked => "blocked",
            Self::Stub => "stub",
            Self::Check => "check",
            Self::Dropped => "dropped",
        }
    }

    /// The emoji the index shows
    pub const fn emoji(self) -> &'static str {
        match self {
            Self::Done => "✅",
            Self::Testing => "🧪",
            Self::Wip => "🚧",
            Self::Bug => "🐛",
            Self::Planned => "📋",
            Self::Idea => "💡",
            Self::Blocked => "⛔",
            Self::Stub => "⬜",
            Self::Check => "🔍",
            Self::Dropped => "❌",
        }
    }

    /// The legend's text of the status
    pub const fn meaning(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Testing => "testing",
            Self::Wip => "in progress",
            Self::Bug => "has known bugs",
            Self::Planned => "planned",
            Self::Idea => "idea",
            Self::Blocked => "blocked",
            Self::Stub => "stub",
            Self::Check => "to check",
            Self::Dropped => "dropped",
        }
    }

    /// The status a feature file's word names
    pub fn from_word(w: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.word() == w)
    }

    /// The status an emoji of a single FEATURES.md names
    pub fn from_emoji(e: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.emoji() == e)
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.word())
    }
}

/// A feature's id: its area and its number in the area, `PLAT-57`
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FeatureId {
    /// Upper-case letters and digits, starting with a letter
    pub area: String,
    /// The number in the area, from 1
    pub number: u32,
}

impl FeatureId {
    /// Reads `AREA-N`: an area of upper-case letters and digits that starts with a letter, a dash, a number from 1
    pub fn parse(s: &str) -> Option<Self> {
        let (area, n) = s.split_once('-')?;
        if !valid_area(area)
            || n.is_empty()
            || !n.bytes().all(|b| b.is_ascii_digit())
            || n.starts_with('0')
        {
            return None;
        }
        Some(Self {
            area: area.to_owned(),
            number: n.parse().ok()?,
        })
    }
}

impl fmt::Display for FeatureId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.area, self.number)
    }
}

/// Whether `s` is an area: upper-case ASCII letters and digits, starting with a letter
pub fn valid_area(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_uppercase())
        && s.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

/// The feature ids in a text: every `AREA-N` token, in order, repeats kept
pub fn ids_in(text: &str) -> Vec<FeatureId> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .filter_map(|t| FeatureId::parse(t.trim_matches('-')))
        .collect()
}

/// The slug of a title: its first four words of ASCII letters and digits, lower case, joined by dashes
pub fn slug(title: &str) -> String {
    /// Words a slug keeps
    const WORDS_MAX: usize = 4;
    title
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(WORDS_MAX)
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}

/// The path of a feature's file relative to the repo's root: `features/<area in lower case>/<ID>-<slug>.md`
pub fn file_path(id: &FeatureId, title: &str) -> String {
    let s = slug(title);
    let name = if s.is_empty() {
        id.to_string()
    } else {
        format!("{id}-{s}")
    };
    format!("{FOLDER}/{}/{name}.md", id.area.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_parse_and_print() {
        let id = FeatureId::parse("PLAT-57").unwrap();
        assert_eq!(id.area, "PLAT");
        assert_eq!(id.number, 57);
        assert_eq!(id.to_string(), "PLAT-57");
        assert!(FeatureId::parse("I2C-1").is_some());
        assert!(FeatureId::parse("plat-1").is_none());
        assert!(FeatureId::parse("2C-1").is_none());
        assert!(FeatureId::parse("PLAT-0").is_none());
        assert!(FeatureId::parse("PLAT-07").is_none());
        assert!(FeatureId::parse("PLAT-").is_none());
    }

    #[test]
    fn ids_in_text() {
        let ids: Vec<String> = ids_in("see PLAT-10, (TL-262) and vhrd_egui CHR-36; a 2-wire bus")
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(ids, ["PLAT-10", "TL-262", "CHR-36"]);
    }

    #[test]
    fn slugs_and_paths() {
        assert_eq!(slug("Demo deep zoom"), "demo-deep-zoom");
        assert_eq!(
            slug("Save as while recording, from disk"),
            "save-as-while-recording"
        );
        assert_eq!(slug("`--version` on Windows"), "version-on-windows");
        let id = FeatureId::parse("PLAT-57").unwrap();
        assert_eq!(
            file_path(&id, "Demo deep zoom"),
            "features/plat/PLAT-57-demo-deep-zoom.md"
        );
        assert_eq!(file_path(&id, "—"), "features/plat/PLAT-57.md");
    }

    #[test]
    fn statuses_round_trip() {
        for s in Status::ALL {
            assert_eq!(Status::from_word(s.word()), Some(s));
            assert_eq!(Status::from_emoji(s.emoji()), Some(s));
        }
    }
}
