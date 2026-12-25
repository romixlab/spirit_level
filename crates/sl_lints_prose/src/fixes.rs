//! Fix commits of the branch: a `Fixes:` trailer names its culprit by a hash that resolves and the culprit's
//! subject (`fixes-tag`), and a fix carries a test (`fix-without-test`), or a later commit does and names the fix in
//! a `Test-For:` trailer.

use crate::commits::branch;
use sl_analysis::Context;
use sl_core::{Confidence, Diagnostic, Params, Span, glob};
use sl_model::git::{self, Commit, Patch};
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) fn run(cx: &Context<'_>) {
    if cx.enabled("fixes-tag")
        && let Some(list) = branch(cx, "fixes-tag")
    {
        for c in list.iter() {
            tags(cx, c);
        }
    }
    if cx.enabled("fix-without-test")
        && let Some(list) = branch(cx, "fix-without-test")
    {
        let rule = FixRule::new(
            &cx.project.root,
            cx.params("fix-without-test"),
            cx.params("fixes-tag"),
        );
        let mut tested = BTreeSet::new();
        for c in list.iter() {
            let (named, wrong) = rule.tests_for(c, Patch::Of(&c.hash), &c.hash);
            tested.extend(named);
            for d in wrong {
                cx.emit(d);
            }
        }
        for c in list
            .iter()
            .filter(|c| waives_itself(c) || !tested.contains(&c.hash))
        {
            if let Ok(Some(why)) = rule.untested(c, Patch::Of(&c.hash)) {
                cx.emit(untested_finding(c, &why, &pushed_help(rule.trailer())));
            }
        }
    }
}

/// A `Fixes:` value: the hash and the quoted subject, if any
fn split_value(v: &str) -> (&str, Option<&str>) {
    let (hash, rest) = v.split_once(char::is_whitespace).unwrap_or((v, ""));
    let rest = rest.trim();
    let subject = rest.strip_prefix("(\"").and_then(|r| r.strip_suffix("\")"));
    (hash, subject)
}

fn tags(cx: &Context<'_>, c: &Commit) {
    let p = cx.params("fixes-tag");
    let key = p.str("trailer");
    let min = p.count("min-hex");
    let root = &cx.project.root;
    for t in c.trailers(key) {
        let (hash, subject) = split_value(&t.value);
        let mut wrong = Vec::new();
        if hash.len() < min || !hash.chars().all(|ch| ch.is_ascii_hexdigit()) {
            wrong.push(format!(
                "`{hash}` is not a hash of {min} or more hex digits"
            ));
        }
        let culprit = git::git(
            root,
            &[
                "log",
                "-1",
                "--format=%H%x1f%s",
                &format!("{hash}^{{commit}}"),
                "--",
            ],
        )
        .ok()
        .and_then(|o| {
            o.trim()
                .split_once('\x1f')
                .map(|(h, s)| (h.to_owned(), s.to_owned()))
        });
        match &culprit {
            None => wrong.push(format!("`{hash}` names no commit of this repository")),
            Some((full, s)) => {
                if !git::is_ancestor(root, full, &c.hash) {
                    wrong.push(format!("`{hash}` is not in the history of the fix"));
                }
                match subject {
                    None => wrong.push(format!(
                        "the culprit's subject is missing: `{hash} (\"{s}\")`"
                    )),
                    Some(q) if q != s => {
                        wrong.push(format!("the quoted subject is not the culprit's: `{s}`"));
                    }
                    Some(_) => {}
                }
            }
        }
        if wrong.is_empty() {
            continue;
        }
        cx.emit(
            Diagnostic::new("fixes-tag", format!("commit:{}:{}", c.subject, t.value), format!("{key}: {} in commit: {}", wrong.join("; "), c.subject))
                .span(Span::new(c.file(), t.line))
                .help(format!("name the commit that brought the bug: `{key}: <12+ hex> (\"<its subject>\")`, as `git log -1 --format='%h (\"%s\")' --abbrev=12 <hash>` prints it")),
        );
    }
}

/// Whether the commit's own trailer waives `fix-without-test`: it cannot be taken back once pushed, so a test that
/// comes later must not leave it a waiver of nothing
fn waives_itself(c: &Commit) -> bool {
    c.trailers("Spirit-Level")
        .any(|t| t.value.contains("fix-without-test") || t.value.contains("P0018"))
}

/// The ways out for a commit that is pushed, and so is never rewritten. The report prints one help for all findings,
/// so it names no hash: each finding shows its own as `commit:<12 hex>`
fn pushed_help(trailer: &str) -> String {
    format!(
        ". Already pushed: add the test in a later commit with the trailer `{trailer}: <hash of the fix>`, or waive this one commit in spirit_level.toml: `[[commit-waivers]]` with `lint = \"fix-without-test\"`, `commit = \"<its hash, 12+ digits>\"` and a `reason`"
    )
}

/// The findings of `fix-without-test` about a commit not made yet: its message, the staged files against `parent`.
/// `fix` and `tags` are the parameters of `fix-without-test` and `fixes-tag`
pub fn staged_fix_diagnostics(
    root: &Path,
    c: &Commit,
    parent: &str,
    fix: &Params,
    tags: &Params,
) -> Result<Vec<Diagnostic>, String> {
    let rule = FixRule::new(root, fix, tags);
    let patch = Patch::Staged(parent);
    let (_, mut out) = rule.tests_for(c, patch, parent);
    if let Some(why) = rule.untested(c, patch)? {
        out.push(untested_finding(c, &why, ""));
    }
    Ok(out)
}

/// `fix-without-test` with its settings, for any commit
struct FixRule<'a> {
    root: &'a Path,
    fix: &'a Params,
    tags: &'a Params,
}

impl<'a> FixRule<'a> {
    fn new(root: &'a Path, fix: &'a Params, tags: &'a Params) -> Self {
        Self { root, fix, tags }
    }

    /// The trailer that names the fix a commit brings the test of
    fn trailer(&self) -> &'a str {
        self.fix.str("trailer")
    }

    /// Why the commit counts as a fix: it has the `Fixes:` trailer, or its subject opens with a fix word
    fn is_fix(&self, c: &Commit) -> Option<String> {
        let key = self.tags.str("trailer");
        if c.trailers(key).next().is_some() {
            return Some(format!("it has a `{key}:` trailer"));
        }
        let first = c
            .subject
            .split(|ch: char| !ch.is_alphanumeric())
            .find(|w| !w.is_empty())
            .unwrap_or_default();
        self.fix
            .list("fix-words")
            .iter()
            .any(|w| w.eq_ignore_ascii_case(first))
            .then(|| format!("its subject opens with `{first}`"))
    }

    fn any(&self, globs: &str, path: &str) -> bool {
        self.fix.list(globs).iter().any(|g| glob::matches(g, path))
    }

    /// Whether the commit changes a test file or adds a line with a test marker
    fn has_test(&self, patch: Patch<'_>, changes: &[git::Change]) -> Result<bool, String> {
        if changes
            .iter()
            .any(|ch| ch.status != 'D' && self.any("tests", &ch.path))
        {
            return Ok(true);
        }
        let markers = self.fix.list("markers");
        Ok(patch
            .added_lines(self.root)?
            .iter()
            .any(|l| markers.iter().any(|m| l.contains(m.as_str()))))
    }

    /// Why the commit is a fix, when it is one that changes code and has no test
    fn untested(&self, c: &Commit, patch: Patch<'_>) -> Result<Option<String>, String> {
        let Some(why) = self.is_fix(c) else {
            return Ok(None);
        };
        let changes = patch.changes(self.root)?;
        // a fix of docs, configuration or tests alone needs no new test
        let code = changes.iter().any(|ch| {
            ch.status != 'D' && self.any("code", &ch.path) && !self.any("tests", &ch.path)
        });
        Ok((code && !self.has_test(patch, &changes)?).then_some(why))
    }

    /// The commits whose test `c` carries by its trailers, and a finding for each trailer that does not count.
    /// `tip` is the commit whose history holds the earlier commits of the branch
    fn tests_for(&self, c: &Commit, patch: Patch<'_>, tip: &str) -> (Vec<String>, Vec<Diagnostic>) {
        let key = self.trailer();
        let min = self.tags.count("min-hex");
        let (mut named, mut wrong) = (Vec::new(), Vec::new());
        if c.trailers(key).next().is_none() {
            return (named, wrong);
        }
        let has_test = patch
            .changes(self.root)
            .and_then(|ch| self.has_test(patch, &ch))
            .unwrap_or(false);
        for t in c.trailers(key) {
            let (hash, _) = split_value(&t.value);
            let why = if hash.len() < min || !hash.chars().all(|ch| ch.is_ascii_hexdigit()) {
                format!("`{hash}` is not a hash of {min} or more hex digits")
            } else {
                match git::commit_hash(self.root, hash) {
                    None => format!("`{hash}` names no commit of this repository"),
                    Some(full) if full == c.hash || !git::is_ancestor(self.root, &full, tip) => {
                        format!("`{hash}` is not an earlier commit of this branch")
                    }
                    Some(_) if !has_test => "the commit adds no test".to_owned(),
                    Some(full) => {
                        named.push(full);
                        continue;
                    }
                }
            };
            wrong.push(
                Diagnostic::new("fix-without-test", format!("commit:{}:{key}:{}", c.subject, t.value), format!("`{key}: {}` does not count, {why}: {}", t.value, c.subject))
                    .span(Span::new(c.file(), t.line))
                    .help(format!("`{key}: <{min}+ hex> (\"<its subject>\")` goes on a commit that adds the test of an earlier fix on the same branch, and names that fix")),
            );
        }
        (named, wrong)
    }
}

/// The finding about a fix with no test: why it counts as a fix, and `more` ways out
fn untested_finding(c: &Commit, why: &str, more: &str) -> Diagnostic {
    Diagnostic::new("fix-without-test", format!("commit:{}", c.subject), format!("a fix ({why}) changes code but adds no test: {}", c.subject))
        .span(Span::new(c.file(), 1))
        .confidence(Confidence::Estimate)
        .help(format!("add a test that fails without the fix to the same commit. No test can hold it (a cfg, feature or manifest fix that the build itself checks, or a bug that needs hardware): name what checks it in a trailer, in the last paragraph of the message: `Spirit-Level: allow(fix-without-test) just check builds it without alloc`{more}"))
}

#[cfg(test)]
mod tests {
    use super::split_value;

    #[test]
    fn values() {
        assert_eq!(
            split_value("0123456789ab (\"Add x\")"),
            ("0123456789ab", Some("Add x"))
        );
        assert_eq!(split_value("0123456789ab"), ("0123456789ab", None));
        assert_eq!(split_value("0123 Add x"), ("0123", None));
    }
}
