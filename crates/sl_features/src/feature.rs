//! One feature file: YAML front matter between `---` lines, then the longer text in Markdown.
//!
//! ```text
//! ---
//! id: PLAT-57
//! title: Demo deep zoom
//! status: done
//! summary: The start-page demo zooms into one lit pixel of the word down to single samples.
//! code:
//!   - crates/domain/sw_demo/src/zoom.rs
//! related: [PLAT-56]
//! ---
//!
//! The column it dives into is marked as scene 1 ends.
//! ```
#![expect(
    clippy::let_underscore_must_use,
    reason = "fmt::Write into a String cannot fail"
)]

use crate::{Ability, Agents, FeatureId, Status, agents, front, yaml};
use std::fmt::{self, Write as _};
use yaml_rust2::{Yaml, YamlLoader};

/// The keys of the front matter, in the order a file writes them
pub const KEYS: [&str; 11] = [
    "id",
    "title",
    "status",
    "later",
    "summary",
    "code",
    "tests",
    "media",
    "related",
    "superseded_by",
    "agents",
];

/// One feature, as its file holds it
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Feature {
    /// Its id, the file name's prefix
    pub id: FeatureId,
    /// A short name, the file name's slug
    pub title: String,
    /// Where it stands
    pub status: Status,
    /// Planned for after the first scope
    pub later: bool,
    /// One sentence: what it does for the user
    pub summary: String,
    /// Where it is built: files and folders relative to the repo's root
    pub code: Vec<String>,
    /// Where it is tested: files and folders relative to the repo's root
    pub tests: Vec<String>,
    /// Screenshots and clips that show it, relative to the repo's root
    pub media: Vec<String>,
    /// Features of the same repo it builds on or goes with
    pub related: Vec<FeatureId>,
    /// The feature that replaces a dropped one
    pub superseded_by: Option<FeatureId>,
    /// What an agent can do with it; None when the file does not say
    pub agents: Option<Agents>,
    /// The longer text: Markdown after the front matter, without its surrounding blank lines
    pub body: String,
}

/// Why a feature file cannot be read
#[derive(Debug)]
pub enum FeatureError {
    /// The file does not start with a `---` line, or the front matter has no closing one
    NoFrontMatter,
    /// The front matter is not YAML
    Yaml(yaml_rust2::ScanError),
    /// The front matter is not a map of keys
    NotAMap,
    /// A required key is missing
    Missing(&'static str),
    /// A key the format does not know
    UnknownKey {
        /// The key
        key: String,
        /// The keys the format knows there
        known: &'static [&'static str],
    },
    /// A key's value has the wrong type or form
    Wrong {
        /// The key
        key: &'static str,
        /// What it should be
        want: &'static str,
    },
    /// An id that is not `AREA-N`
    BadId {
        /// The key that holds it
        key: &'static str,
        /// The value
        value: String,
    },
    /// A status word the format does not know
    UnknownStatus(String),
    /// The `agents` block cannot be read
    Agents(Box<Self>),
}

impl fmt::Display for FeatureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoFrontMatter => f.write_str("no front matter: the file starts with a `---` line and the front matter ends with one"),
            Self::Yaml(e) => write!(f, "the front matter is not YAML: {e}"),
            Self::NotAMap => f.write_str("not a map of keys"),
            Self::Missing(k) => write!(f, "the front matter has no `{k}`"),
            Self::UnknownKey { key, known } => {
                write!(f, "unknown key `{key}` (the keys: {})", known.join(", "))
            }
            Self::Wrong { key, want } => write!(f, "`{key}` is not {want}"),
            Self::BadId { key, value } => write!(f, "`{key}` names `{value}`, not an id AREA-N"),
            Self::UnknownStatus(s) => write!(
                f,
                "unknown status `{s}` (the statuses: {})",
                Status::ALL.map(Status::word).join(", ")
            ),
            Self::Agents(e) => write!(f, "`agents`: {e}"),
        }
    }
}

impl std::error::Error for FeatureError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Yaml(e) => Some(e),
            Self::Agents(e) => Some(e),
            _ => None,
        }
    }
}

/// The front matter's map, the keys checked against the format
fn map(front: &str) -> Result<yaml_rust2::yaml::Hash, FeatureError> {
    let docs = YamlLoader::load_from_str(front).map_err(FeatureError::Yaml)?;
    let Some(Yaml::Hash(h)) = docs.into_iter().next() else {
        return Err(FeatureError::NotAMap);
    };
    known_keys(&h, &KEYS)?;
    Ok(h)
}

/// Every key of a map is one of `known`
fn known_keys(
    h: &yaml_rust2::yaml::Hash,
    known: &'static [&'static str],
) -> Result<(), FeatureError> {
    for k in h.keys() {
        let key = k.as_str().unwrap_or_default();
        if !known.contains(&key) {
            return Err(FeatureError::UnknownKey {
                key: key.to_owned(),
                known,
            });
        }
    }
    Ok(())
}

/// The values of the front matter, or of a map in it, read by key
struct Front(yaml_rust2::yaml::Hash);

impl Front {
    fn get(&self, key: &str) -> Option<&Yaml> {
        self.0.get(&Yaml::String(key.to_owned()))
    }

    fn string(&self, key: &'static str) -> Result<String, FeatureError> {
        match self.get(key) {
            None | Some(Yaml::Null) => Err(FeatureError::Missing(key)),
            Some(Yaml::String(s)) if !s.trim().is_empty() => Ok(s.trim().to_owned()),
            Some(_) => Err(FeatureError::Wrong {
                key,
                want: "a text",
            }),
        }
    }

    fn line(&self, key: &'static str) -> Result<String, FeatureError> {
        let s = self.string(key)?;
        if s.contains('\n') {
            return Err(FeatureError::Wrong {
                key,
                want: "one line",
            });
        }
        Ok(s)
    }

    fn id(&self, key: &'static str) -> Result<FeatureId, FeatureError> {
        let s = self.line(key)?;
        FeatureId::parse(&s).ok_or(FeatureError::BadId { key, value: s })
    }

    fn list(&self, key: &'static str) -> Result<Vec<String>, FeatureError> {
        match self.get(key) {
            None | Some(Yaml::Null) => Ok(Vec::new()),
            Some(Yaml::Array(a)) => a
                .iter()
                .map(|v| match v {
                    Yaml::String(s) if !s.trim().is_empty() => Ok(s.trim().to_owned()),
                    _ => Err(FeatureError::Wrong {
                        key,
                        want: "a list of texts",
                    }),
                })
                .collect(),
            Some(_) => Err(FeatureError::Wrong {
                key,
                want: "a list",
            }),
        }
    }

    fn flag(&self, key: &'static str) -> Result<bool, FeatureError> {
        match self.get(key) {
            None | Some(Yaml::Null) => Ok(false),
            Some(Yaml::Boolean(b)) => Ok(*b),
            Some(_) => Err(FeatureError::Wrong {
                key,
                want: "true or false",
            }),
        }
    }
}

/// The `agents` block: what an agent can do, or why the feature is nothing for one
fn agents_block(v: &Yaml) -> Result<Agents, FeatureError> {
    let Yaml::Hash(h) = v else {
        return Err(FeatureError::NotAMap);
    };
    known_keys(h, &agents::KEYS)?;
    let b = Front(h.clone());
    if b.get("inside").is_some() {
        if h.len() > 1 {
            return Err(FeatureError::Wrong {
                key: "inside",
                want: "alone: it stands in place of all other keys",
            });
        }
        return Ok(Agents::Inside(b.line("inside")?));
    }
    let reach = b.list("reach")?;
    if reach.is_empty() {
        return Err(FeatureError::Missing("reach"));
    }
    Ok(Agents::Can(Ability {
        area: b.line("area")?,
        can: b.line("can")?,
        reach,
        lacks: match b.get("lacks") {
            None | Some(Yaml::Null) => None,
            Some(_) => Some(b.line("lacks")?),
        },
        words: b.list("words")?,
    }))
}

impl Feature {
    /// Reads a feature file
    ///
    /// # Errors
    /// The front matter is missing, is not YAML, lacks a required key (`id`, `title`, `status`, `summary`), has a
    /// key the format does not know, or a value of the wrong form; so does its `agents` block
    pub fn parse(text: &str) -> Result<Self, FeatureError> {
        let (front, body) = front::split(text).ok_or(FeatureError::NoFrontMatter)?;
        let f = Front(map(front)?);
        let status = f.line("status")?;
        let related = f
            .list("related")?
            .into_iter()
            .map(|r| {
                FeatureId::parse(&r).ok_or(FeatureError::BadId {
                    key: "related",
                    value: r,
                })
            })
            .collect::<Result<_, _>>()?;
        let superseded_by = match f.get("superseded_by") {
            None | Some(Yaml::Null) => None,
            Some(_) => Some(f.id("superseded_by")?),
        };
        let agents = f
            .get("agents")
            .map(agents_block)
            .transpose()
            .map_err(|e| FeatureError::Agents(Box::new(e)))?;
        Ok(Self {
            id: f.id("id")?,
            title: f.line("title")?,
            status: Status::from_word(&status).ok_or(FeatureError::UnknownStatus(status))?,
            later: f.flag("later")?,
            summary: f.line("summary")?,
            code: f.list("code")?,
            tests: f.list("tests")?,
            media: f.list("media")?,
            related,
            superseded_by,
            agents,
            body: body.trim().to_owned(),
        })
    }

    /// The file's text: the front matter in the format's key order, then the body
    pub fn render(&self) -> String {
        let mut s = String::from("---\n");
        let _ = writeln!(s, "id: {}", self.id);
        let _ = writeln!(s, "title: {}", yaml::scalar(&self.title));
        let _ = writeln!(s, "status: {}", self.status.word());
        if self.later {
            s.push_str("later: true\n");
        }
        let _ = writeln!(s, "summary: {}", yaml::scalar(&self.summary));
        for (key, list) in [
            ("code", &self.code),
            ("tests", &self.tests),
            ("media", &self.media),
        ] {
            if !list.is_empty() {
                let _ = writeln!(s, "{key}:");
                for p in list {
                    let _ = writeln!(s, "  - {}", yaml::scalar(p));
                }
            }
        }
        if !self.related.is_empty() {
            let ids: Vec<String> = self.related.iter().map(ToString::to_string).collect();
            let _ = writeln!(s, "related: [{}]", ids.join(", "));
        }
        if let Some(by) = &self.superseded_by {
            let _ = writeln!(s, "superseded_by: {by}");
        }
        if let Some(a) = &self.agents {
            a.render(&mut s);
        }
        s.push_str("---\n");
        if !self.body.is_empty() {
            let _ = write!(s, "\n{}\n", self.body);
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "---\nid: PLAT-57\ntitle: Demo deep zoom\nstatus: done\nsummary: The demo zooms into one pixel.\ncode:\n  - crates/domain/sw_demo/src/zoom.rs\nrelated: [PLAT-56]\n---\n\nThe column it dives into is marked.\n";

    #[test]
    fn a_file_reads_and_writes_back_the_same() {
        let f = Feature::parse(FILE).unwrap();
        assert_eq!(f.id.to_string(), "PLAT-57");
        assert_eq!(f.status, Status::Done);
        assert_eq!(f.code, ["crates/domain/sw_demo/src/zoom.rs"]);
        assert_eq!(f.related, [FeatureId::parse("PLAT-56").unwrap()]);
        assert_eq!(f.body, "The column it dives into is marked.");
        assert_eq!(f.render(), FILE);
    }

    #[test]
    fn quoted_values_and_an_empty_body_write_back() {
        let f = Feature {
            title: "`--version`: on Windows".to_owned(),
            later: true,
            superseded_by: FeatureId::parse("PLAT-58"),
            status: Status::Dropped,
            body: String::new(),
            ..Feature::parse(FILE).unwrap()
        };
        let text = f.render();
        assert!(text.ends_with("superseded_by: PLAT-58\n---\n"), "{text}");
        assert_eq!(Feature::parse(&text).unwrap(), f);
    }

    /// A feature file whose front matter ends with `block`
    fn with_block(block: &str) -> String {
        FILE.replace(
            "related: [PLAT-56]\n",
            &format!("related: [PLAT-56]\n{block}"),
        )
    }

    #[test]
    fn an_agents_block_reads_and_writes_back_the_same() {
        let text = with_block(
            "agents:\n  area: can\n  can: Turn frames into signals by a DBC file.\n  reach: [session.can.dbc, scopewright export]\n  lacks: \"It reads no ARXML: only DBC.\"\n  words: [J1939, \"a, b\"]\n",
        );
        let f = Feature::parse(&text).unwrap();
        let Some(Agents::Can(a)) = &f.agents else {
            panic!("no ability: {:?}", f.agents);
        };
        assert_eq!(a.area, "can");
        assert_eq!(a.reach, ["session.can.dbc", "scopewright export"]);
        assert_eq!(a.lacks.as_deref(), Some("It reads no ARXML: only DBC."));
        assert_eq!(a.words, ["J1939", "a, b"]);
        assert_eq!(f.render(), text);

        let text = with_block("agents:\n  inside: a test that failed under load\n");
        let f = Feature::parse(&text).unwrap();
        assert_eq!(
            f.agents,
            Some(Agents::Inside("a test that failed under load".to_owned()))
        );
        assert_eq!(f.render(), text);
    }

    #[test]
    fn broken_agents_blocks_say_why() {
        let err = |b: &str| Feature::parse(&with_block(b)).unwrap_err().to_string();
        assert_eq!(err("agents:\n"), "`agents`: not a map of keys");
        assert_eq!(err("agents: can\n"), "`agents`: not a map of keys");
        assert_eq!(
            err("agents:\n  inside: x\n  area: can\n"),
            "`agents`: `inside` is not alone: it stands in place of all other keys"
        );
        assert_eq!(
            err("agents:\n  area: can\n  can: Send a frame.\n"),
            "`agents`: the front matter has no `reach`"
        );
        assert_eq!(
            err("agents:\n  can: Send a frame.\n  reach: [a.b]\n"),
            "`agents`: the front matter has no `area`"
        );
        assert_eq!(
            err("agents:\n  area: can\n  can: Send a frame.\n  reach: a.b\n"),
            "`agents`: `reach` is not a list"
        );
        assert_eq!(
            err("agents:\n  area: can\n  cam: Send a frame.\n"),
            "`agents`: unknown key `cam` (the keys: area, can, reach, lacks, words, inside)"
        );
    }

    #[test]
    fn broken_files_say_why() {
        let err = |t: &str| Feature::parse(t).unwrap_err().to_string();
        assert!(err("id: X-1\n").contains("no front matter"));
        assert!(err("---\nid: X-1\n").contains("no front matter"));
        assert!(err("---\nid: PLAT-1\ntitle: t\nstatus: done\n---\n").contains("no `summary`"));
        assert!(
            err("---\nid: PLAT-1\ntitle: t\nstatus: finished\nsummary: s\n---\n")
                .contains("unknown status `finished`")
        );
        assert!(
            err("---\nid: plat-1\ntitle: t\nstatus: done\nsummary: s\n---\n").contains("not an id")
        );
        assert!(
            err("---\nid: PLAT-1\ntitle: t\nstatus: done\nsummary: s\nowner: x\n---\n")
                .contains("unknown key `owner`")
        );
        assert!(
            err("---\nid: PLAT-1\ntitle: t\nstatus: done\nsummary: s\ncode: x\n---\n")
                .contains("`code` is not a list")
        );
        assert!(
            err("---\nid: PLAT-1\ntitle: t\nstatus: done\nsummary: s\nrelated: [x]\n---\n")
                .contains("`related` names `x`")
        );
        assert!(err("---\n- a\n---\n").contains("not a map"));
    }
}
