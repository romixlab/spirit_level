//! The findings about commits: those the `[[commit-waivers]]` of `spirit_level.toml` allow, and those of a commit
//! not made yet.

use crate::{apply_levels, invalid_waivers, unused_waivers, waiver};
use sl_config::{CommitWaiver, Config, Env};
use sl_core::{Diagnostic, Level, Span};
use sl_model::Project;
use sl_model::git::{self, Commit};
use std::collections::BTreeSet;

/// Allows the findings of the lint and commit each `[[commit-waivers]]` entry names, with its reason; the
/// `waiver-unused` findings of the entries that allowed nothing, when their lint ran and read the commits
pub(crate) fn apply_waivers(
    diagnostics: &mut [Diagnostic],
    project: &Project,
    config: &Config,
    ran: &BTreeSet<String>,
) -> Vec<Diagnostic> {
    let mut unused = Vec::new();
    if config.commit_waivers.is_empty() {
        return unused;
    }
    let checked = project.commits_checked();
    for w in &config.commit_waivers {
        let Some((_, list)) = checked
            .iter()
            .find(|(lint, _)| *lint == w.lint && ran.contains(lint))
        else {
            continue;
        };
        let places: Vec<String> = list
            .iter()
            .filter(|c| w.names(&c.hash))
            .map(Commit::file)
            .collect();
        let mut used = false;
        for d in diagnostics
            .iter_mut()
            .filter(|d| d.lint == w.lint && d.allowed.is_none())
        {
            if d.primary().is_some_and(|p| places.contains(&p.file)) {
                d.allowed = Some(w.reason.clone());
                used = true;
            }
        }
        if !used {
            unused.push(unused_finding(project, w, !places.is_empty()));
        }
    }
    unused
}

/// The finding about an entry that allowed nothing. One whose commit the lint does not check is a warning at most: it
/// lands together with its commit, and must not fail the base branch from that moment on
fn unused_finding(project: &Project, w: &CommitWaiver, checked: bool) -> Diagnostic {
    let root = &project.root;
    let why = if checked {
        "the lint finds nothing in that commit"
    } else {
        match git::commit_hash(root, &w.commit) {
            None => "it names no commit of this repository",
            Some(full) if git::is_ancestor(root, &full, "HEAD") => {
                "the lint no longer checks that commit: the base already has it, or it is not after the lint's `after`"
            }
            Some(_) => "that commit is not on this branch",
        }
    };
    let d = Diagnostic::new(
        "waiver-unused",
        format!("commit-waivers:{}:{}", w.lint, w.commit),
        format!(
            "the waiver of {} for commit {} allows nothing, {why}: remove it",
            w.lint, w.commit
        ),
    )
    .span(Span::new(w.origin.file.clone(), w.origin.line));
    if checked { d } else { d.at_most(Level::Warn) }
}

/// The findings about a commit not made yet, as a run would report them once it exists.
///
/// They are at the project's levels, those the waivers in its own message cover allowed, with the findings about
/// these waivers added. `judged` are the lints that gave `diagnostics`.
pub fn judge_message(
    c: &Commit,
    mut diagnostics: Vec<Diagnostic>,
    judged: &[&str],
    config: &Config,
    env: &Env<'_>,
) -> Vec<Diagnostic> {
    apply_levels(&mut diagnostics, config);
    let resolve = |name: &str| env.lints.iter().find(|m| m.is(name)).map(|m| m.id);
    let judged: Vec<String> = judged.iter().map(|&l| l.to_owned()).collect();
    let (waivers, problems) = waiver::of_commit(c, &judged, &resolve, env.today, env.version);
    let used = crate::apply_waivers(&mut diagnostics, &waivers);
    let mut about: Vec<Diagnostic> = Vec::new();
    if config.enabled("waiver-invalid") {
        about.extend(invalid_waivers(problems));
    }
    if config.enabled("waiver-unused") {
        let ran: BTreeSet<String> = judged.into_iter().collect();
        about.extend(unused_waivers(&waivers, &used, &ran));
    }
    apply_levels(&mut about, config);
    diagnostics.extend(about);
    diagnostics
}
