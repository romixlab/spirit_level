//! Results kept for a later run: a part of the lints runs on its own, on another machine say, and a later run on the
//! same source takes its results in.
//!
//! [`Saved`] holds what the analyses found, before levels, waivers and the baseline. So the later run judges all
//! findings together, and its report is the one a single run over every lint gives. A lint that no saved result
//! covers runs in the later run: nothing can be left out. [`Saved::merge`] refuses results that do not fit together.

use crate::{NotRun, Skipped, Timing};
use serde::{Deserialize, Serialize};
use sl_analysis::Split;
use sl_core::{Diagnostic, Shard};
use std::collections::{BTreeMap, BTreeSet};

/// The format of [`Saved`] as JSON
pub const SCHEMA: &str = "spirit_level.saved/1";

/// What a run is about: two runs with the same origin check the same source with the same lints
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    /// The version of `spirit_level`
    pub version: String,
    /// The source, as [`sl_model::git::tracked_state`] gives it
    pub source: String,
    /// Whether the run lands a branch
    pub landing: bool,
}

/// What the analyses of a run gave, before it is judged
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Findings {
    /// Lints that ran
    pub ran: Vec<String>,
    /// Lints enabled but not run
    pub not_run: Vec<NotRun>,
    /// Lints enabled but skipped
    pub skipped: Vec<Skipped>,
    /// The findings, no level set
    pub diagnostics: Vec<Diagnostic>,
    /// The findings of `tool-version` about the tools that ran
    pub untested: Vec<Diagnostic>,
    /// Time per analysis
    pub timings: Vec<Timing>,
    /// How a run over a share of the crates split them, by lint
    pub splits: BTreeMap<String, Split>,
}

/// The results of a run, kept for a later one
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    /// [`SCHEMA`]
    pub schema: String,
    /// What they are about
    pub origin: Origin,
    /// The share of the crates the run checked; None for all of them
    pub shard: Option<Shard>,
    /// What the analyses gave
    pub findings: Findings,
}

impl Findings {
    /// The lints these findings settle: they ran, could not run or had nothing to apply to
    pub(crate) fn lints(&self) -> BTreeSet<String> {
        let ids = self.not_run.iter().map(|n| &n.lint);
        let ids = ids.chain(self.skipped.iter().map(|s| &s.lint));
        ids.chain(&self.ran).cloned().collect()
    }

    /// Adds `other`. What the shares of one lint both say (a tool outside its tested range, a missing target) stays
    /// once; a lint one share could not run did not run
    pub(crate) fn add(&mut self, other: Self) {
        fn new<T: PartialEq>(into: &mut Vec<T>, from: Vec<T>) {
            for x in from {
                if !into.contains(&x) {
                    into.push(x);
                }
            }
        }
        new(&mut self.ran, other.ran);
        for n in other.not_run {
            if !self.not_run.iter().any(|m| m.lint == n.lint) {
                self.not_run.push(n);
            }
        }
        new(&mut self.skipped, other.skipped);
        new(&mut self.untested, other.untested);
        self.diagnostics.extend(other.diagnostics);
        self.timings.extend(other.timings);
        self.splits.extend(other.splits);
        let not_run: BTreeSet<&str> = self.not_run.iter().map(|n| n.lint.as_str()).collect();
        self.ran.retain(|l| !not_run.contains(l.as_str()));
        self.diagnostics
            .retain(|d| !not_run.contains(d.lint.as_str()));
    }

    /// Leaves out every lint of `lints`, as if it had not been selected
    pub(crate) fn forget(&mut self, lints: &BTreeSet<String>) {
        self.ran.retain(|l| !lints.contains(l));
        self.not_run.retain(|n| !lints.contains(&n.lint));
        self.skipped.retain(|s| !lints.contains(&s.lint));
        self.diagnostics.retain(|d| !lints.contains(&d.lint));
        self.splits.retain(|l, _| !lints.contains(l));
    }
}

impl Saved {
    /// Puts the results of several runs about `origin` together. An error says which results do not belong here:
    /// another source or version, a lint twice, a share that is missing, or shares that do not split
    /// the crates the same way
    pub fn merge(saved: Vec<Self>, origin: &Origin) -> Result<Findings, String> {
        let mut shares: BTreeMap<String, Vec<Option<Shard>>> = BTreeMap::new();
        let mut all = Findings::default();
        for s in saved {
            if s.schema != SCHEMA {
                return Err(format!("a saved result is {}, not {SCHEMA}", s.schema));
            }
            if s.origin != *origin {
                return Err(format!(
                    "a saved result is about {}, this run about {}",
                    describe(&s.origin),
                    describe(origin)
                ));
            }
            for l in s.findings.lints() {
                shares.entry(l).or_default().push(s.shard);
            }
            if s.shard.is_some() {
                one_split(&s.findings, &all)?;
            }
            all.add(s.findings);
        }
        for (lint, got) in &shares {
            complete(lint, got)?;
        }
        Ok(all)
    }
}

fn describe(o: &Origin) -> String {
    let landing = if o.landing { ", landing" } else { "" };
    format!("{} (spirit_level {}{landing})", o.source.trim(), o.version)
}

/// Whether each lint of a share says how it split the crates, and as the shares before it did: then the shares
/// together are all the crates
fn one_split(share: &Findings, before: &Findings) -> Result<(), String> {
    for lint in &share.ran {
        let split = share.splits.get(lint);
        let other = before.splits.get(lint);
        if split.is_none() || other.is_some_and(|o| Some(o) != split) {
            return Err(format!(
                "the saved results of {lint} do not split the crates the same way"
            ));
        }
    }
    Ok(())
}

/// Whether the shares `got` of one lint are all its crates, each once
fn complete(lint: &str, got: &[Option<Shard>]) -> Result<(), String> {
    let twice = || format!("the saved results hold {lint} twice");
    let Some(first) = got[0] else {
        return if got.len() == 1 { Ok(()) } else { Err(twice()) };
    };
    for want in first.all() {
        match got.iter().filter(|g| **g == Some(want)).count() {
            0 => {
                return Err(format!(
                    "the saved results of {lint} lack the share {want} of its crates"
                ));
            }
            1 => {}
            _ => return Err(twice()),
        }
    }
    // a whole run or a share of another split beside them
    if got.len() == first.all().count() {
        Ok(())
    } else {
        Err(twice())
    }
}

#[cfg(test)]
mod tests {
    use super::{Findings, Origin, SCHEMA, Saved};
    use sl_core::Shard;

    fn origin(source: &str) -> Origin {
        Origin {
            version: "1.0.0".into(),
            source: source.into(),
            landing: false,
        }
    }

    fn part(lint: &str, shard: Option<&str>) -> Saved {
        Saved {
            schema: SCHEMA.into(),
            origin: origin("abc"),
            shard: shard.map(|s| s.parse::<Shard>().expect("a share")),
            findings: Findings {
                ran: vec![lint.into()],
                splits: [(lint.to_owned(), vec![vec!["a".to_owned()]])].into(),
                ..Findings::default()
            },
        }
    }

    fn merge(parts: &[(&str, Option<&str>)]) -> Result<Vec<String>, String> {
        let parts = parts.iter().map(|(l, s)| part(l, *s)).collect();
        Saved::merge(parts, &origin("abc")).map(|f| f.ran)
    }

    #[test]
    fn every_share_once_is_the_whole_lint() {
        let ran = merge(&[("w", Some("2/2")), ("d", None), ("w", Some("1/2"))]);
        assert_eq!(ran, Ok(vec!["w".to_owned(), "d".to_owned()]));
    }

    #[test]
    fn a_missing_share_is_named() {
        let e = merge(&[("w", Some("1/3")), ("w", Some("3/3"))]).unwrap_err();
        assert!(e.contains("lack the share 2/3"), "{e}");
    }

    #[test]
    fn shares_of_another_split_are_refused() {
        let (a, mut b) = (part("w", Some("1/2")), part("w", Some("2/2")));
        for other in [Some(vec![vec!["b".to_owned()]]), None] {
            b.findings.splits = other.map(|s| ("w".to_owned(), s)).into_iter().collect();
            let e = Saved::merge(vec![a.clone(), b.clone()], &origin("abc")).unwrap_err();
            assert!(e.contains("the same way"), "{e}");
        }
    }

    #[test]
    fn a_lint_is_taken_once() {
        for parts in [
            [("w", None), ("w", None)].as_slice(),
            &[("w", Some("1/1")), ("w", None)],
            &[("w", Some("1/2")), ("w", Some("2/2")), ("w", Some("2/2"))],
            &[("w", Some("1/2")), ("w", Some("2/2")), ("w", Some("1/3"))],
        ] {
            let e = merge(parts).unwrap_err();
            assert!(e.contains("twice"), "{e}");
        }
    }

    #[test]
    fn another_source_is_refused() {
        let e = Saved::merge(vec![part("w", None)], &origin("def")).unwrap_err();
        assert!(e.contains("abc") && e.contains("def"), "{e}");
    }
}
