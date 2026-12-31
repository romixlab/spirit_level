//! A single FEATURES.md turned into the folder (`spl features split`): one file per item, the areas file and the
//! index.
//!
//! The item's first sentence becomes the summary, the rest of its text the body, unchanged but for its first
//! paragraph, which is wrapped anew. A first sentence over [`crate::SUMMARY_WORDS_MAX`] words stays in the body
//! too, for a person to shorten the summary. Paths in backticks that name one file or folder of the repo become `code`,
//! `tests` and `media`; ids of the repo's other features become `related`. A trailing `` `later` `` sets `later`.

use crate::legacy::{self, Item, Legacy};
use crate::tracker::Entry;
use crate::{Area, Areas, Feature, FeatureId, Tracker, file_path, ids_in};
use std::collections::BTreeSet;
use std::fmt;

/// The width the first paragraph of a body is wrapped to
const WIDTH_MAX: usize = 120;

/// The extensions of screenshots and clips
const MEDIA_EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "gif", "webp", "webm", "mp4"];

/// Why a FEATURES.md cannot be turned into the folder
#[derive(Debug, PartialEq, Eq)]
pub enum ConvertError {
    /// An item has no status emoji
    NoStatus {
        /// Its id
        id: String,
        /// Its line
        line: u32,
    },
    /// Two items have one id
    Twice {
        /// The id
        id: String,
        /// The second item's line
        line: u32,
    },
    /// The file holds no items
    Empty,
}

impl fmt::Display for ConvertError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoStatus { id, line } => {
                write!(f, "line {line}: {id} starts with no status emoji")
            }
            Self::Twice { id, line } => write!(f, "line {line}: {id} is defined twice"),
            Self::Empty => f.write_str("no item `- <status> **ID title**: text` found"),
        }
    }
}

impl std::error::Error for ConvertError {}

/// The folder a FEATURES.md becomes: its areas and features, each with the path of its file
///
/// `files` are the repo's files relative to its root (`git ls-files`); paths in the text resolve against them.
///
/// # Errors
/// An item has no status, an id is defined twice, or the text holds no items
pub fn convert(text: &str, files: &[String]) -> Result<Tracker, ConvertError> {
    let l = legacy::parse(text);
    if l.items.is_empty() {
        return Err(ConvertError::Empty);
    }
    let known = check(&l)?;
    let paths = Paths::new(files);
    let features = l
        .items
        .iter()
        .map(|i| {
            let feature = feature(i, &known, &paths);
            Entry {
                path: file_path(&feature.id, &feature.title),
                feature,
            }
        })
        .collect();
    let mut t = Tracker {
        areas: areas(&l),
        features,
        problems: Vec::new(),
    };
    let order: Vec<String> = t.areas.areas.iter().map(|a| a.id.clone()).collect();
    t.features.sort_by_key(|e| {
        (
            order.iter().position(|a| *a == e.feature.id.area),
            e.feature.id.clone(),
        )
    });
    Ok(t)
}

/// Every item has a status and its own id; the ids
fn check(l: &Legacy) -> Result<BTreeSet<FeatureId>, ConvertError> {
    let mut known = BTreeSet::new();
    for i in &l.items {
        if i.status.is_none() {
            return Err(ConvertError::NoStatus {
                id: i.id.to_string(),
                line: i.line,
            });
        }
        if !known.insert(i.id.clone()) {
            return Err(ConvertError::Twice {
                id: i.id.to_string(),
                line: i.line,
            });
        }
    }
    Ok(known)
}

/// The areas in the order the items name them first, titled by their section when it holds only that area
fn areas(l: &Legacy) -> Areas {
    let mut out: Vec<Area> = Vec::new();
    for i in &l.items {
        if out.iter().any(|a| a.id == i.id.area) {
            continue;
        }
        let title = i
            .section
            .map(|s| &l.sections[s])
            .filter(|s| s.areas == [i.id.area.clone()])
            .map_or_else(|| i.id.area.clone(), |s| s.title.clone());
        out.push(Area {
            id: i.id.area.clone(),
            title,
        });
    }
    Areas {
        title: l.title.clone(),
        intro: l.intro.clone(),
        areas: out,
    }
}

/// One item as a feature
fn feature(i: &Item, known: &BTreeSet<FeatureId>, paths: &Paths) -> Feature {
    let split = i
        .rest
        .iter()
        .position(|r| r.trim().is_empty() || r.starts_with("- "))
        .unwrap_or(i.rest.len());
    let mut lead = std::iter::once(i.first.as_str())
        .chain(i.rest[..split].iter().map(|r| r.trim()))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let later = lead.ends_with("`later`");
    if later {
        lead = lead.trim_end_matches("`later`").trim_end().to_owned();
    }
    let (first, more) = first_sentence(&lead);
    let summary = capitalized(first);
    let title = if i.title.is_empty() {
        title_of(&summary)
    } else {
        i.title.clone()
    };
    // a summary too long to stay one is shortened by a person: the body keeps the whole sentence meanwhile
    let long = first.split_whitespace().count() > crate::SUMMARY_WORDS_MAX;
    let mut body = if long {
        wrap(&capitalized(&lead), WIDTH_MAX)
    } else {
        wrap(more, WIDTH_MAX)
    };
    let tail = i.rest[split..].join("\n");
    if !tail.trim().is_empty() {
        if !body.is_empty() {
            body.push_str("\n\n");
        }
        body.push_str(tail.trim());
    }
    let all = format!("{} {}", i.first, i.rest.join("\n"));
    let (code, tests, media) = paths.named(&all);
    let mut related: Vec<FeatureId> = Vec::new();
    for id in ids_in(&all) {
        if id != i.id && known.contains(&id) && !related.contains(&id) {
            related.push(id);
        }
    }
    Feature {
        id: i.id.clone(),
        title,
        status: i.status.unwrap_or(crate::Status::Planned),
        later,
        summary,
        code,
        tests,
        media,
        related,
        superseded_by: None,
        agents: None,
        body: relinked(&body),
    }
}

/// The first sentence of a text and the rest: up to the first `. ` outside code spans and parentheses
fn first_sentence(text: &str) -> (&str, &str) {
    let mut code = false;
    let mut depth = 0_i32;
    let bytes = text.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'`' => code = !code,
            b'(' if !code => depth += 1,
            b')' if !code => depth -= 1,
            b'.' if !code && depth <= 0 && bytes.get(i + 1) == Some(&b' ') => {
                return (&text[..=i], text[i + 1..].trim_start());
            }
            _ => {}
        }
    }
    (text, "")
}

/// A body with its relative Markdown links made relative to the feature's file, two folders below the root:
/// `[x](BUILDING.md)` becomes `[x](../../BUILDING.md)`. Web links, anchors and absolute paths stay.
fn relinked(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(i) = rest.find("](") {
        let (head, target) = rest.split_at(i + 2);
        out.push_str(head);
        let local = !(target.starts_with(['#', '/', '<'])
            || target
                .split(['/', ')'])
                .next()
                .is_some_and(|t| t.contains(':')));
        if local && !target.starts_with(')') {
            out.push_str("../../");
        }
        rest = target;
    }
    out.push_str(rest);
    out
}

/// A text with its first letter in upper case
fn capitalized(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// A title for an item that has none: its summary up to the first `:`, `,` or `.`, at most six words
fn title_of(summary: &str) -> String {
    /// Words a made-up title keeps
    const WORDS_MAX: usize = 6;
    let clause = summary
        .split([':', ',', '.', ';'])
        .next()
        .unwrap_or(summary);
    clause
        .split_whitespace()
        .take(WORDS_MAX)
        .collect::<Vec<_>>()
        .join(" ")
}

/// A paragraph wrapped at spaces to lines of at most `width` characters (a longer word keeps its own line)
fn wrap(text: &str, width: usize) -> String {
    let mut out = String::new();
    let mut line_len = 0;
    for w in text.split_whitespace() {
        let n = w.chars().count();
        if line_len > 0 && line_len + 1 + n > width {
            out.push('\n');
            line_len = 0;
        } else if line_len > 0 {
            out.push(' ');
            line_len += 1;
        }
        out.push_str(w);
        line_len += n;
    }
    out
}

/// The repo's files and folders, to resolve the paths an item names
struct Paths {
    files: BTreeSet<String>,
    dirs: BTreeSet<String>,
}

impl Paths {
    fn new(files: &[String]) -> Self {
        let mut dirs = BTreeSet::new();
        for f in files {
            let mut at = 0;
            while let Some(i) = f[at..].find('/') {
                dirs.insert(f[..at + i].to_owned());
                at += i + 1;
            }
        }
        Self {
            files: files.iter().cloned().collect(),
            dirs,
        }
    }

    /// The one file or folder `token` names: itself, else the only one whose path ends with `/token`
    fn resolve(&self, token: &str) -> Option<String> {
        let t = token.trim_end_matches('/');
        if self.files.contains(t) || self.dirs.contains(t) {
            return Some(t.to_owned());
        }
        let tail = format!("/{t}");
        let mut hits = self
            .files
            .iter()
            .chain(&self.dirs)
            .filter(|p| p.ends_with(&tail));
        let one = hits.next()?;
        hits.next().is_none().then(|| one.clone())
    }

    /// The code, test and media paths a text names in backticks
    fn named(&self, text: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
        let (mut code, mut tests, mut media) = (Vec::new(), Vec::new(), Vec::new());
        for token in text.split('`').skip(1).step_by(2) {
            if !looks_like_path(token) {
                continue;
            }
            let Some(p) = self.resolve(token) else {
                continue;
            };
            let list = if MEDIA_EXTENSIONS
                .iter()
                .any(|e| p.ends_with(&format!(".{e}")))
            {
                &mut media
            } else if p.starts_with("tests/") || p.contains("/tests/") || p.ends_with("/tests") {
                &mut tests
            } else {
                &mut code
            };
            if !list.contains(&p) {
                list.push(p);
            }
        }
        (code, tests, media)
    }
}

/// A token that may name a file or folder: no spaces or code, a `/` or a file extension
fn looks_like_path(t: &str) -> bool {
    !t.is_empty()
        && !t.contains([' ', '(', '*', '<', '{', '=', '\'', '"'])
        && !t.contains("::")
        && !t.starts_with(['-', '.', '/'])
        && (t.contains('/')
            || t.rsplit_once('.').is_some_and(|(a, e)| {
                !a.is_empty() && e.len() <= 4 && e.chars().all(|c| c.is_ascii_lowercase())
            }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "# X features

What X does.

## Platform (`PLAT`)

- ✅ **PLAT-1 App window**: top bar with build info and the app menu (`crates/x`). A second sentence
  names PLAT-2 and `pages.rs`, snapshot `window.png`.
  - Done: tests in `tests/it/ui.rs`.
- 📋 **PLAT-2 Packages**: Linux first (Arch, Debian). `later`
- 📋 **PLAT-3 Long**: one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen
  seventeen eighteen nineteen twenty twenty-one twenty-two twenty-three twenty-four twenty-five twenty-six. More.

## Later areas

- 💡 `CAN-1` DBC files, decoded: names for frames.
";

    fn files() -> Vec<String> {
        [
            "crates/x/src/lib.rs",
            "crates/x/src/pages.rs",
            "crates/x/tests/it/ui.rs",
            "crates/x/tests/snapshots/window.png",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    #[test]
    fn items_become_feature_files() {
        let t = convert(TEXT, &files()).unwrap();
        assert_eq!(t.areas.title, "X features");
        assert_eq!(t.areas.intro, "What X does.");
        let areas: Vec<(&str, &str)> = t
            .areas
            .areas
            .iter()
            .map(|a| (a.id.as_str(), a.title.as_str()))
            .collect();
        assert_eq!(areas, [("PLAT", "Platform"), ("CAN", "CAN")]);
        let paths: Vec<&str> = t.features.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "features/plat/PLAT-1-app-window.md",
                "features/plat/PLAT-2-packages.md",
                "features/plat/PLAT-3-long.md",
                "features/can/CAN-1-dbc-files.md"
            ]
        );
        let a = &t.features[0].feature;
        assert_eq!(
            a.summary,
            "Top bar with build info and the app menu (`crates/x`)."
        );
        assert_eq!(
            a.body,
            "A second sentence names PLAT-2 and `pages.rs`, snapshot `window.png`.\n\n- Done: tests in `tests/it/ui.rs`."
        );
        assert_eq!(a.code, ["crates/x", "crates/x/src/pages.rs"]);
        assert_eq!(a.tests, ["crates/x/tests/it/ui.rs"]);
        assert_eq!(a.media, ["crates/x/tests/snapshots/window.png"]);
        assert_eq!(a.related, [FeatureId::parse("PLAT-2").unwrap()]);
        let b = &t.features[1].feature;
        assert!(b.later);
        assert_eq!(
            (b.summary.as_str(), b.body.as_str()),
            ("Linux first (Arch, Debian).", "")
        );
        let c = &t.features[2].feature;
        assert!(
            c.body.starts_with("One two three") && c.body.ends_with("twenty-six. More."),
            "{}",
            c.body
        );
        assert_eq!(t.features[3].feature.title, "DBC files");
    }

    #[test]
    fn broken_files_are_refused() {
        assert_eq!(convert("# X\n", &[]).unwrap_err(), ConvertError::Empty);
        let twice = "# X\n- ✅ **A-1 a**: x\n- ✅ **A-1 b**: y\n";
        assert_eq!(
            convert(twice, &[]).unwrap_err(),
            ConvertError::Twice {
                id: "A-1".to_owned(),
                line: 3
            }
        );
        let bare = "# X\n- **A-1 a**: x\n";
        assert_eq!(
            convert(bare, &[]).unwrap_err(),
            ConvertError::NoStatus {
                id: "A-1".to_owned(),
                line: 2
            }
        );
    }

    #[test]
    fn sentences_and_wrapping() {
        assert_eq!(first_sentence("a (b. c) d. e"), ("a (b. c) d.", "e"));
        assert_eq!(first_sentence("a `x. y` b. c"), ("a `x. y` b.", "c"));
        assert_eq!(first_sentence("no stop"), ("no stop", ""));
        assert_eq!(wrap("aa bb cc", 5), "aa bb\ncc");
    }

    #[test]
    fn relative_links_climb_out_of_the_area_folder() {
        assert_eq!(
            relinked(
                "[a](BUILDING.md), [b](docs/x.md#y), [c](https://x.org), [d](#top), [e](mailto:a@b)"
            ),
            "[a](../../BUILDING.md), [b](../../docs/x.md#y), [c](https://x.org), [d](#top), [e](mailto:a@b)"
        );
    }
}
