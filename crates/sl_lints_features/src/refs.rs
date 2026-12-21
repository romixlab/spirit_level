//! `feature-refs`: the ids that related features, CHANGELOG entries and to-do comments (`TODO(DEV-3)`) name exist.
//!
//! Only ids of the repo's own areas are checked: a text may name another project's feature (`eventfull's TL-270`).
//! A CHANGELOG entry names its ids in parentheses at its end (`- Add the demo (PLAT-57).`); only those count.

use sl_analysis::Context;
use sl_core::{Diagnostic, Span};
use sl_features::{FeatureId, Tracker, ids_in, legacy};
use std::collections::BTreeSet;

/// The ids a repo defines and its areas
pub(crate) struct Known {
    ids: BTreeSet<FeatureId>,
    areas: BTreeSet<String>,
    /// The related and superseded-by ids of each feature: (its file, the key, the id)
    named: Vec<(String, &'static str, FeatureId)>,
    /// Where the ids are defined, for the help text
    home: &'static str,
}

impl Known {
    /// The ids of the folder
    pub(crate) fn folder(t: &Tracker) -> Self {
        let mut named = Vec::new();
        for e in &t.features {
            for id in &e.feature.related {
                named.push((e.path.clone(), "related", id.clone()));
            }
            if let Some(id) = &e.feature.superseded_by {
                named.push((e.path.clone(), "superseded_by", id.clone()));
            }
        }
        let ids: BTreeSet<FeatureId> = t.features.iter().map(|e| e.feature.id.clone()).collect();
        let mut areas: BTreeSet<String> = t.areas.areas.iter().map(|a| a.id.clone()).collect();
        areas.extend(ids.iter().map(|i| i.area.clone()));
        Self {
            ids,
            areas,
            named,
            home: "features/",
        }
    }

    /// The ids of a single FEATURES.md
    pub(crate) fn legacy(text: &str) -> Self {
        let ids: BTreeSet<FeatureId> = legacy::ids(text).into_iter().map(|(id, _)| id).collect();
        let areas = ids.iter().map(|i| i.area.clone()).collect();
        Self {
            ids,
            areas,
            named: Vec::new(),
            home: "FEATURES.md",
        }
    }

    /// An id of an own area that is not defined
    fn missing(&self, id: &FeatureId) -> bool {
        self.areas.contains(&id.area) && !self.ids.contains(id)
    }
}

pub(crate) fn run(cx: &Context<'_>, k: &Known) {
    if !cx.enabled("feature-refs") || k.ids.is_empty() {
        return;
    }
    for (path, key, id) in &k.named {
        if !k.ids.contains(id) {
            emit(
                cx,
                k,
                Span::new(path.clone(), 0),
                &format!("its {key} names {id}"),
                id,
            );
        }
    }
    let changelog = cx.params("feature-refs").str("changelog").to_owned();
    if !changelog.is_empty()
        && let Some(text) = cx.project.read(&changelog)
    {
        for (i, line) in text.lines().enumerate() {
            for id in entry_ids(line).iter().filter(|id| k.missing(id)) {
                emit(
                    cx,
                    k,
                    Span::new(changelog.clone(), i as u32 + 1),
                    "an entry names",
                    id,
                );
            }
        }
    }
    for pkg in &cx.project.packages {
        for src in cx.project.sources(pkg) {
            for (i, line) in src.text.lines().enumerate() {
                for id in todo_ids(line).iter().filter(|id| k.missing(id)) {
                    emit(
                        cx,
                        k,
                        Span::new(src.rel.clone(), i as u32 + 1),
                        "a TODO names",
                        id,
                    );
                }
            }
        }
    }
}

fn emit(cx: &Context<'_>, k: &Known, span: Span, what: &str, id: &FeatureId) {
    cx.emit(
        Diagnostic::new(
            "feature-refs",
            format!("{}:{}:{id}", span.file, span.line),
            format!("{what} {id}, which {} does not define", k.home),
        )
        .span(span)
        .help("name an existing feature, or add the feature with a new id"),
    );
}

/// The ids in the parentheses that end a CHANGELOG entry (`- Add the demo (PLAT-57, PLAT-60).`)
fn entry_ids(line: &str) -> Vec<FeatureId> {
    let Some(entry) = line.strip_prefix("- ") else {
        return Vec::new();
    };
    let end = entry.trim_end().trim_end_matches('.');
    let Some(inner) = end
        .strip_suffix(')')
        .and_then(|e| e.rsplit_once('('))
        .map(|(_, i)| i)
    else {
        return Vec::new();
    };
    ids_in(inner)
}

/// The ids of the to-do markers on a line (`TODO(DEV-3)`)
fn todo_ids(line: &str) -> Vec<FeatureId> {
    line.split("TODO(")
        .skip(1)
        .filter_map(|rest| rest.split_once(')'))
        .flat_map(|(inner, _)| ids_in(inner))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(ids: &[FeatureId]) -> Vec<String> {
        ids.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn changelog_entries_name_ids_at_their_end() {
        assert_eq!(
            strings(&entry_ids("- Add the demo (PLAT-57, PLAT-60).")),
            ["PLAT-57", "PLAT-60"]
        );
        assert_eq!(strings(&entry_ids("- Add the demo (PLAT-57)")), ["PLAT-57"]);
        assert_eq!(
            strings(&entry_ids("- Take eventfull's TL-270 fix.")),
            Vec::<String>::new()
        );
        assert_eq!(strings(&entry_ids("Prose (PLAT-1).")), Vec::<String>::new());
    }

    #[test]
    fn todos_name_ids_in_their_parentheses() {
        assert_eq!(
            strings(&todo_ids("// TODO(DEV-3): x, see TL-1; TODO(PWR-2) y")),
            ["DEV-3", "PWR-2"]
        );
        assert_eq!(strings(&todo_ids("// TODO: TL-1")), Vec::<String>::new());
    }
}
