//! A single `FEATURES.md`, read as items.
//!
//! An item is a `- ` line at column 0 that starts with a status emoji and an id
//! (`- ✅ **PLAT-57 Demo deep zoom**: text` or ``- ✅ `CFG-3` text``), with the indented lines that follow it.
//! `## ` headings are the sections; the areas a heading names in backticks (``## Buses (`UART`, `I2C`)``) are its.

use crate::{FeatureId, Status};

/// A `## ` section
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    /// The heading without the areas in parentheses
    pub title: String,
    /// The areas the heading names in backticks
    pub areas: Vec<String>,
}

/// One item: a feature
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// Its line (1-based)
    pub line: u32,
    /// Its id
    pub id: FeatureId,
    /// Its status; None when the line starts with no status emoji
    pub status: Option<Status>,
    /// The name after the id inside the bold or a backticked slug; empty when it has none
    pub title: String,
    /// The text after the name on the item's first line
    pub first: String,
    /// The lines after the first, one indent level removed; blank lines kept
    pub rest: Vec<String>,
    /// The section it is under, an index into [`Legacy::sections`]; None before the first
    pub section: Option<usize>,
}

/// A single FEATURES.md
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Legacy {
    /// The `# ` heading
    pub title: String,
    /// The first paragraph under it
    pub intro: String,
    /// The `## ` sections in order
    pub sections: Vec<Section>,
    /// The items in order
    pub items: Vec<Item>,
}

/// The id, title and text after them of an item's first line without its `- ` marker; None when no id starts it
fn head(rest: &str) -> Option<(Option<Status>, FeatureId, String, String)> {
    let (status, rest) = match rest.split_once(' ') {
        Some((e, r)) if Status::from_emoji(e).is_some() => (Status::from_emoji(e), r.trim_start()),
        _ => (None, rest),
    };
    if let Some(bold) = rest.strip_prefix("**") {
        let (inner, after) = bold.split_once("**")?;
        let (id, name) = inner.split_once(' ').unwrap_or((inner, ""));
        let id = FeatureId::parse(id.trim_end_matches(':'))?;
        let first = match after.strip_prefix(':') {
            Some(a) => a.trim_start().to_owned(),
            None if after.trim().is_empty() || name.is_empty() => after.trim_start().to_owned(),
            // the bold starts a sentence: `**SCR-1 Scripting and a CLI** over the command API.`
            None => format!("{name} {}", after.trim_start()),
        };
        return Some((status, id, name.trim().to_owned(), first));
    }
    let code = rest.strip_prefix('`')?;
    let (id, after) = code.split_once('`')?;
    let id = FeatureId::parse(id)?;
    let after = after.trim_start();
    if let Some(slug) = after.strip_prefix('`')
        && let Some((name, more)) = slug.split_once('`')
        && let Some(more) = more.strip_prefix(':')
    {
        return Some((status, id, name.to_owned(), more.trim_start().to_owned()));
    }
    Some((status, id, String::new(), after.to_owned()))
}

/// A `## ` heading's title and the areas it names in backticks inside its last parentheses
fn section(heading: &str) -> Section {
    if let Some(open) = heading.rfind(" (")
        && heading.ends_with(')')
    {
        let inside = &heading[open + 2..heading.len() - 1];
        let areas: Vec<String> = inside
            .split(',')
            .map(|a| a.trim().trim_matches('`').to_owned())
            .collect();
        if areas.iter().all(|a| crate::valid_area(a)) {
            return Section {
                title: heading[..open].trim().to_owned(),
                areas,
            };
        }
    }
    Section {
        title: heading.trim().to_owned(),
        areas: Vec::new(),
    }
}

/// Reads a single FEATURES.md
pub fn parse(text: &str) -> Legacy {
    let mut l = Legacy::default();
    let mut open = false;
    let mut blanks = 0;
    let mut intro: Option<Vec<&str>> = None;
    for (i, line) in text.lines().enumerate() {
        if let Some(t) = line.strip_prefix("# ") {
            l.title = t.trim().to_owned();
            intro = Some(Vec::new());
            continue;
        }
        if let Some(lines) = &mut intro {
            if line.trim().is_empty() && !lines.is_empty() || line.starts_with(['#', '-']) {
                l.intro = lines.join("\n");
                intro = None;
            } else if !line.trim().is_empty() {
                lines.push(line);
                continue;
            }
        }
        if let Some(h) = line.strip_prefix("## ") {
            l.sections.push(section(h));
            open = false;
        } else if let Some(rest) = line.strip_prefix("- ") {
            open = match head(rest) {
                Some((status, id, title, first)) => {
                    l.items.push(Item {
                        line: i as u32 + 1,
                        id,
                        status,
                        title,
                        first,
                        rest: Vec::new(),
                        section: l.sections.len().checked_sub(1),
                    });
                    true
                }
                None => false,
            };
            blanks = 0;
        } else if line.trim().is_empty() {
            blanks += 1;
        } else if open
            && line.starts_with("  ")
            && let Some(item) = l.items.last_mut()
        {
            for _ in 0..blanks {
                item.rest.push(String::new());
            }
            blanks = 0;
            item.rest
                .push(line.strip_prefix("  ").unwrap_or(line).to_owned());
        } else {
            open = false;
            blanks = 0;
        }
    }
    if let Some(lines) = intro {
        l.intro = lines.join("\n");
    }
    l
}

/// The ids a single FEATURES.md defines, with their lines: its items' ids, and those that start a heading
/// (`### DESIGN-1: Flags`)
pub fn ids(text: &str) -> Vec<(FeatureId, u32)> {
    let mut out: Vec<(FeatureId, u32)> = parse(text)
        .items
        .into_iter()
        .map(|i| (i.id, i.line))
        .collect();
    for (i, line) in text.lines().enumerate() {
        if let Some(h) = line.strip_prefix("### ")
            && let Some(id) = h.split([' ', ':']).next().and_then(FeatureId::parse)
        {
            out.push((id, i as u32 + 1));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "# X features and roadmap

This file is the source of truth.
It says what X does.

## How to use this file

- **Status**: ✅ done.

## Platform (`PLAT`)

- ✅ **PLAT-1 App window**: top bar with build info
  and the app menu (`crates/x`).
  - Done: a sub item
    wrapped.

- 🐛 **PLAT-2 A bug**: it breaks. `later`
- 📋 **SCR-1 Scripting and a CLI** over the command API (AI-1). `later`

## Buses (`UART`, `I2C`)

- ✅ `I2C-1` `bus-scan`: scans the bus.
- 💡 `UART-2` Baud detection, from the edges.
Not part of the item.

### DESIGN-1: Flags
";

    #[test]
    fn items_sections_and_intro_read() {
        let l = parse(TEXT);
        assert_eq!(l.title, "X features and roadmap");
        assert_eq!(
            l.intro,
            "This file is the source of truth.\nIt says what X does."
        );
        assert_eq!(
            l.sections,
            [
                Section {
                    title: "How to use this file".to_owned(),
                    areas: vec![]
                },
                Section {
                    title: "Platform".to_owned(),
                    areas: vec!["PLAT".to_owned()]
                },
                Section {
                    title: "Buses".to_owned(),
                    areas: vec!["UART".to_owned(), "I2C".to_owned()]
                },
            ]
        );
        let ids: Vec<String> = l.items.iter().map(|i| i.id.to_string()).collect();
        assert_eq!(ids, ["PLAT-1", "PLAT-2", "SCR-1", "I2C-1", "UART-2"]);
        let a = &l.items[0];
        assert_eq!(
            (a.line, a.status, a.title.as_str()),
            (12, Some(Status::Done), "App window")
        );
        assert_eq!(a.first, "top bar with build info");
        assert_eq!(
            a.rest,
            [
                "and the app menu (`crates/x`).",
                "- Done: a sub item",
                "  wrapped."
            ]
        );
        assert_eq!(a.section, Some(1));
        assert_eq!(
            l.items[2].first,
            "Scripting and a CLI over the command API (AI-1). `later`"
        );
        assert_eq!(
            (l.items[3].title.as_str(), l.items[3].first.as_str()),
            ("bus-scan", "scans the bus.")
        );
        assert_eq!(
            (l.items[4].title.as_str(), l.items[4].first.as_str()),
            ("", "Baud detection, from the edges.")
        );
        assert_eq!(l.items[4].rest, Vec::<String>::new());
    }

    #[test]
    fn ids_include_headings() {
        let ids: Vec<String> = ids(TEXT).iter().map(|(i, n)| format!("{i}:{n}")).collect();
        assert_eq!(
            ids,
            [
                "PLAT-1:12",
                "PLAT-2:17",
                "SCR-1:18",
                "I2C-1:22",
                "UART-2:23",
                "DESIGN-1:26"
            ]
        );
    }
}
