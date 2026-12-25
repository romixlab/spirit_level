//! `[[commit-waivers]]` entries: one commit let through one lint of the `commits` category.
//!
//! ```toml
//! [[commit-waivers]]
//! lint = "fix-without-test"
//! commit = "b4596aaf7163"              # the full hash, or at least its first 12 digits
//! reason = "a cfg fix of the build: just check is its test"
//! ```
//!
//! For a commit that is pushed, so its message can take no `Spirit-Level:` trailer any more. Every other commit,
//! and every other lint about this one, is judged as before.

use crate::reader::Reader;
use crate::{ConfigError, Origin, unknown_lint};
use sl_core::LintMeta;

/// The fewest hex digits that name a commit
const HEX_MIN: usize = 12;

/// The category of the lints that judge commits
const CATEGORY: &str = "commits";

/// One commit let through one lint
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct CommitWaiver {
    /// The lint
    pub lint: String,
    /// The commit's hash or its first digits, lowercase
    pub commit: String,
    /// Why
    pub reason: String,
    /// Where it is written
    pub origin: Origin,
}

impl CommitWaiver {
    /// Whether it names the commit with this full hash
    pub fn names(&self, hash: &str) -> bool {
        hash.starts_with(&self.commit)
    }

    /// Reads an entry; None after adding what is wrong with it to `errs`
    pub(crate) fn read(
        mut t: Reader<'_>,
        lints: &[&'static LintMeta],
        errs: &mut Vec<ConfigError>,
    ) -> Option<Self> {
        let before = errs.len();
        let origin = Origin {
            file: t.file.rel.clone(),
            line: t.line("").max(t.line("lint")),
        };
        let name = t.str("lint", errs).unwrap_or_default();
        let commit = t
            .str("commit", errs)
            .unwrap_or_default()
            .to_ascii_lowercase();
        let reason = t.opt_str("reason", errs).unwrap_or_default();
        let meta = lints.iter().find(|m| m.is(&name));
        if t.table.get("lint").is_some_and(toml_edit::Item::is_str) {
            match meta {
                None => errs.push(t.err("lint", unknown_lint(&name, lints))),
                Some(m) if m.category != CATEGORY => errs.push(t.err(
                    "lint",
                    format!(
                        "a commit waiver is for a lint of the {CATEGORY} category, and {} is of {}",
                        m.id, m.category
                    ),
                )),
                Some(_) => {}
            }
        }
        if t.table.get("commit").is_some_and(toml_edit::Item::is_str)
            && (commit.len() < HEX_MIN || !commit.chars().all(|c| c.is_ascii_hexdigit()))
        {
            errs.push(t.err(
                "commit",
                format!("commit = {commit:?}: give the full hash or at least its first {HEX_MIN} hex digits"),
            ));
        }
        if reason.trim().is_empty() {
            errs.push(ConfigError::new(
                &origin.file,
                origin.line,
                "a commit waiver needs a reason: say why this commit is right as it is",
            ));
        }
        t.finish(errs);
        (errs.len() == before).then_some(())?;
        Some(Self {
            lint: meta?.id.to_owned(),
            commit,
            reason,
            origin,
        })
    }
}
