//! Commit hygiene of the branch: a `Tested:` line says how each commit was tested (`commit-tested-line`), and a
//! moved file is not edited in the same commit beyond its paths (`commit-mixed-move`).

use crate::commits::branch;
use sl_analysis::Context;
use sl_core::{Confidence, Diagnostic, Params, Span, glob};
use sl_model::git::{Commit, Patch};
use std::path::Path;

/// The way out for a commit that is pushed; the finding shows its hash as `commit:<12 hex>`
const PUSHED: &str = ". Already pushed: waive this one commit in spirit_level.toml: `[[commit-waivers]]` with `lint = \"commit-mixed-move\"`, `commit = \"<its hash, 12+ digits>\"` and a `reason`";

pub(crate) fn run(cx: &Context<'_>) {
    if cx.enabled("commit-tested-line")
        && let Some(list) = branch(cx, "commit-tested-line")
    {
        for c in list.iter() {
            tested(cx, c);
        }
    }
    if cx.enabled("commit-mixed-move")
        && let Some(list) = branch(cx, "commit-mixed-move")
    {
        for c in list.iter() {
            let params = cx.params("commit-mixed-move");
            for d in
                moves(&cx.project.root, c, Patch::Of(&c.hash), params, PUSHED).unwrap_or_default()
            {
                cx.emit(d);
            }
        }
    }
}

/// The `commit-tested-line` finding of `c`, pure like [`crate::commits::subject_diagnostic`].
pub fn tested_diagnostic(c: &Commit, key: &str) -> Option<Diagnostic> {
    if c.lines(key).any(|v| !v.is_empty()) {
        return None;
    }
    Some(
        Diagnostic::new("commit-tested-line", format!("commit:{}", c.subject), format!("no `{key}:` line says how the commit was tested: {}", c.subject))
            .span(Span::new(c.file(), 1))
            .help(format!("add a line `{key}: <what ran>` (`just test --changed`, a reproducer); nothing ran: `{key}: not tested`, and what could not be done")),
    )
}

fn tested(cx: &Context<'_>, c: &Commit) {
    let key = cx.params("commit-tested-line").str("trailer");
    if let Some(d) = tested_diagnostic(c, key) {
        cx.emit(d);
    }
}

/// Whether a changed line only names paths: a `use`, a `mod`, or a line that mentions a module path
fn path_line(l: &str, prefixes: &[String]) -> bool {
    let t = l.trim();
    t.is_empty()
        || prefixes.iter().any(|p| t.starts_with(p.as_str()))
        || ["crate::", "super::", "self::"]
            .iter()
            .any(|p| t.contains(p))
}

/// The findings of `commit-mixed-move` about a commit not made yet: the staged files against `parent`
pub fn staged_move_diagnostics(
    root: &Path,
    c: &Commit,
    parent: &str,
    params: &Params,
) -> Result<Vec<Diagnostic>, String> {
    moves(root, c, Patch::Staged(parent), params, "")
}

fn moves(
    root: &Path,
    c: &Commit,
    patch: Patch<'_>,
    p: &Params,
    more: &str,
) -> Result<Vec<Diagnostic>, String> {
    let mut out = Vec::new();
    for ch in patch
        .changes(root)?
        .iter()
        .filter(|ch| ch.status == 'R' && ch.similarity.is_some_and(|s| s.get() < 100))
    {
        let Some(from) = &ch.from else { continue };
        if !p.list("files").iter().any(|g| glob::matches(g, &ch.path)) {
            continue;
        }
        let edited = patch
            .changed_lines(root, &[from, &ch.path])?
            .iter()
            .filter(|l| !path_line(&l[1..], p.list("path-lines")))
            .count();
        if edited == 0 {
            continue;
        }
        out.push(
            Diagnostic::new("commit-mixed-move", format!("commit:{}:{}", c.subject, ch.path), format!("{from} moved to {} and {edited} lines changed beyond paths in one commit: {}", ch.path, c.subject))
                .span(Span::new(c.file(), 1))
                .confidence(Confidence::Estimate)
                .help(format!("move in one commit (paths and `use` lines only), edit in the next: the history then shows the move as a move. Where the two cannot be split, say why in a trailer, in the last paragraph of the message: `Spirit-Level: allow(commit-mixed-move) <reason>`{more}")),
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::path_line;

    #[test]
    fn paths() {
        let p = ["use ".to_owned(), "mod ".to_owned()];
        assert!(path_line("use crate::a::B;", &p));
        assert!(path_line("    let x = super::f();", &p));
        assert!(!path_line("    let x = 1;", &p));
    }
}
