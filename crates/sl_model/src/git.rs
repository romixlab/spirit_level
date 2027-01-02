//! The commits of a branch, read with git: `base..HEAD`, merges left out, oldest first.
//!
//! The commits the base's upstream has are left out too: a local `main` behind its remote would count pushed history
//! as the branch's work.
//!
//! A commit's findings are placed at `commit:<12 hex>` with the line of its message (the subject is line 1). The
//! engine reads `Spirit-Level: allow(lint) reason` trailers of the commits a lint checked as waivers of that commit.

use crate::project::command;
use exact_units::Percent;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// One commit of the branch
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    /// The full hash
    pub hash: String,
    /// The hash, abbreviated to 12
    pub short: String,
    /// The first line
    pub subject: String,
    /// The lines after the blank line, trailers left out
    pub body: Vec<String>,
    /// The trailers (`Fixes: ...`, `Co-Authored-By: ...`): key, value and the line in the message
    pub trailers: Vec<Trailer>,
}

/// A `Key: value` line at the end of a commit message
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trailer {
    /// The key as written
    pub key: String,
    /// The value
    pub value: String,
    /// The line in the message, the subject being 1
    pub line: u32,
}

/// A file a commit changed
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// git's status letter: `A`, `M`, `D`, `R` (renamed), `C` (copied), `T`
    pub status: char,
    /// The path after the commit
    pub path: String,
    /// The path before, for a rename or a copy
    pub from: Option<String>,
    /// The similarity git found for a rename or a copy, in percent
    pub similarity: Option<Percent<u8>>,
}

impl Commit {
    /// The place of a finding about line `line` of the message
    pub fn file(&self) -> String {
        format!("commit:{}", self.short)
    }

    /// The trailers whose key is `key`, case-insensitive (git's own rule)
    pub fn trailers<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a Trailer> {
        self.trailers
            .iter()
            .filter(move |t| t.key.eq_ignore_ascii_case(key))
    }

    /// The values of the `key: value` lines, in the trailers or in the body, key case-insensitive
    pub fn lines<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> {
        let body = self.body.iter().filter_map(|l| trailer(l));
        self.trailers
            .iter()
            .map(|t| (t.key.as_str(), t.value.as_str()))
            .chain(body)
            .filter(move |(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v)
    }
}

/// A commit list, or why it could not be read
type Read = Result<Arc<[Commit]>, String>;

/// The commit lists read during a run, by base, and the commits each lint checked
#[derive(Debug, Default)]
pub(crate) struct Cache {
    read: Mutex<BTreeMap<String, Read>>,
    checked: Mutex<BTreeMap<String, Arc<[Commit]>>>,
}

impl Cache {
    pub(crate) fn get(&self, root: &Path, base: &str) -> Result<Arc<[Commit]>, String> {
        let mut map = self
            .read
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.entry(base.to_owned())
            .or_insert_with(|| read(root, base).map(Arc::from))
            .clone()
    }

    pub(crate) fn check(&self, lint: &str, commits: Arc<[Commit]>) {
        self.checked
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(lint.to_owned(), commits);
    }

    pub(crate) fn checked(&self) -> Vec<(String, Arc<[Commit]>)> {
        self.checked
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .map(|(l, c)| (l.clone(), c.clone()))
            .collect()
    }
}

/// Runs git in `root`; its standard output, or its error output as the error
pub fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = command("git", root)
        .args(args)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// Whether a base names a set of tags (`v*`, `ww_gpio-v*`) rather than one branch, tag or commit
pub fn is_tag_glob(base: &str) -> bool {
    base.contains(['*', '?', '['])
}

/// The newest tag reachable from HEAD that matches `glob`, newest by version order (`v0.10.0` after `v0.9.1`);
/// `None` when no tag matches
pub fn newest_tag(root: &Path, glob: &str) -> Result<Option<String>, String> {
    let out = git(
        root,
        &[
            "tag",
            "--list",
            "--merged",
            "HEAD",
            "--sort=-v:refname",
            glob,
        ],
    )?;
    Ok(out.lines().next().map(str::to_owned))
}

/// The remote-tracking branch a local branch follows: its upstream, else `origin/<branch>`; `None` when `base` is no
/// local branch or neither is known here
fn upstream(root: &Path, base: &str) -> Option<String> {
    let resolve = |rev: &str| {
        git(root, &["rev-parse", "--verify", "--quiet", rev])
            .ok()
            .map(|h| h.trim().to_owned())
    };
    resolve(&format!("refs/heads/{base}"))?;
    resolve(&format!("{base}@{{upstream}}^{{commit}}"))
        .or_else(|| resolve(&format!("refs/remotes/origin/{base}^{{commit}}")))
}

fn read(root: &Path, base: &str) -> Result<Vec<Commit>, String> {
    git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{base}^{{commit}}"),
        ],
    )
    .map_err(|e| format!("`{base}` is not a commit here: {e}"))?;
    let mut args = vec![
        "log".to_owned(),
        "--no-merges".to_owned(),
        "--reverse".to_owned(),
        "--format=%H%x1f%B%x1e".to_owned(),
        format!("{base}..HEAD"),
    ];
    args.extend(upstream(root, base).map(|u| format!("^{u}")));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let log = git(root, &args)?;
    Ok(log
        .split('\x1e')
        .filter_map(|rec| {
            let (hash, msg) = rec.trim_start_matches('\n').split_once('\x1f')?;
            parse(hash, msg)
        })
        .collect())
}

/// A commit from its hash and message
pub fn parse(hash: &str, msg: &str) -> Option<Commit> {
    let lines: Vec<&str> = msg.trim_end().lines().collect();
    let subject = (*lines.first()?).to_owned();
    // the trailer block: the last paragraph, when every line of it is a trailer
    let start = lines
        .iter()
        .rposition(|l| l.trim().is_empty())
        .map_or(lines.len(), |i| i + 1);
    let block_is_trailers =
        start > 1 && start < lines.len() && lines[start..].iter().all(|l| trailer(l).is_some());
    let mut body = Vec::new();
    let mut trailers = Vec::new();
    for (i, l) in lines.iter().enumerate().skip(1) {
        match trailer(l) {
            Some((key, value)) if block_is_trailers && i >= start => trailers.push(Trailer {
                key: key.to_owned(),
                value: value.to_owned(),
                line: i as u32 + 1,
            }),
            _ if i >= start && block_is_trailers => {}
            _ => body.push((*l).to_owned()),
        }
    }
    while body.first().is_some_and(|l| l.trim().is_empty()) {
        body.remove(0);
    }
    while body.last().is_some_and(|l| l.trim().is_empty()) {
        body.pop();
    }
    Some(Commit {
        hash: hash.to_owned(),
        short: hash.chars().take(12).collect(),
        subject,
        body,
        trailers,
    })
}

/// `Key: value` with a key of letters, digits and dashes
fn trailer(l: &str) -> Option<(&str, &str)> {
    let (k, v) = l.split_once(':')?;
    (!k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .then_some((k, v.trim()))
}

/// Where the diff of a commit is read
#[derive(Clone, Copy, Debug)]
pub enum Patch<'a> {
    /// A commit, by its hash: against its parent
    Of(&'a str),
    /// The index, for a commit not made yet: against the commit or tree that will be its parent
    Staged(&'a str),
}

impl Patch<'_> {
    /// Runs the diff with `opts`, renames found, limited to the paths `only` (from the top of the worktree)
    fn read(self, root: &Path, opts: &[&str], only: &[&str]) -> Result<String, String> {
        let mut args = match self {
            Self::Of(hash) => vec!["show", "--format=", "-M", hash],
            Self::Staged(parent) => vec![
                "diff-index",
                "--cached",
                "--no-ext-diff",
                "--no-textconv",
                "-M",
                parent,
            ],
        };
        args.splice(1..1, opts.iter().copied());
        args.push("--");
        let only: Vec<String> = only.iter().map(|p| format!(":(top,literal){p}")).collect();
        args.extend(only.iter().map(String::as_str));
        git(root, &args)
    }

    /// The files changed, renames and copies found by git
    pub fn changes(self, root: &Path) -> Result<Vec<Change>, String> {
        Ok(name_status(&self.read(
            root,
            &["--name-status", "-C", "-z"],
            &[],
        )?))
    }

    /// The lines added
    pub fn added_lines(self, root: &Path) -> Result<Vec<String>, String> {
        let out = self.read(root, &["-p", "-U0", "--no-color"], &[])?;
        Ok(out
            .lines()
            .filter(|l| !l.starts_with("+++ "))
            .filter_map(|l| l.strip_prefix('+').map(str::to_owned))
            .collect())
    }

    /// The lines added and removed in the paths `only`, each with its sign
    pub fn changed_lines(self, root: &Path, only: &[&str]) -> Result<Vec<String>, String> {
        let out = self.read(root, &["-p", "-U0", "--no-color"], only)?;
        Ok(out
            .lines()
            .filter(|l| l.starts_with(['+', '-']) && !l.starts_with("+++") && !l.starts_with("---"))
            .map(str::to_owned)
            .collect())
    }
}

/// The changes in git's `--name-status -z` output
fn name_status(out: &str) -> Vec<Change> {
    let mut parts = out.split('\0').filter(|s| !s.is_empty());
    let mut v = Vec::new();
    while let Some(st) = parts.next() {
        let status = st.chars().next().unwrap_or('M');
        let similarity = st[status.len_utf8()..].parse().ok().map(Percent::new);
        let first = parts.next().unwrap_or_default().to_owned();
        let (path, from) = if matches!(status, 'R' | 'C') {
            (parts.next().unwrap_or_default().to_owned(), Some(first))
        } else {
            (first, None)
        };
        v.push(Change {
            status,
            path,
            from,
            similarity,
        });
    }
    v
}

/// The full hash of the commit `rev` names; None when it names none here
pub fn commit_hash(root: &Path, rev: &str) -> Option<String> {
    git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &format!("{rev}^{{commit}}"),
        ],
    )
    .ok()
    .map(|h| h.trim().to_owned())
}

/// What the tracked files of the checkout hold, as one line: the commit, and a digest of what differs from it.
///
/// Two checkouts with the same line have the same tracked files. An error without git or without a commit.
pub fn tracked_state(root: &Path) -> Result<String, String> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let head = git(root, &["rev-parse", "--verify", "HEAD"])?;
    let changes = git(root, &["diff", "--binary", "--no-ext-diff", "HEAD"])?;
    let head = head.trim();
    if changes.is_empty() {
        return Ok(head.to_owned());
    }
    let mut h = DefaultHasher::new();
    changes.hash(&mut h);
    Ok(format!("{head} with changes {:016x}", h.finish()))
}

/// Whether the commit `old` is `new` or in its history
pub fn is_ancestor(root: &Path, old: &str, new: &str) -> bool {
    git(root, &["merge-base", "--is-ancestor", old, new]).is_ok()
}

#[cfg(test)]
mod tests {
    use super::{is_tag_glob, parse};

    #[test]
    fn a_glob_names_tags_and_a_name_one_ref() {
        assert!(is_tag_glob("v*"));
        assert!(is_tag_glob("ww_gpio-v[0-9]*"));
        assert!(!is_tag_glob("main"));
        assert!(!is_tag_glob("origin/main"));
        assert!(!is_tag_glob("v1.2.0"));
    }

    #[test]
    fn trailers_are_the_last_paragraph() {
        let c = parse(
            "0123456789abcdef",
            "Fix the parser\n\nNote: kept\n\nFixes: 0123456789ab (\"Add parser\")\nCo-Authored-By: A <a@b>\n",
        )
        .expect("a commit");
        assert_eq!(c.body, ["Note: kept"]);
        assert_eq!(c.trailers.len(), 2);
        assert_eq!(c.trailers[0].line, 5);
        assert_eq!(c.trailers("fixes").count(), 1);
    }

    #[test]
    fn a_body_alone_is_no_trailer_block() {
        let c = parse("ab", "Subject\n\nsee foo: bar\n").expect("a commit");
        assert_eq!(c.body, ["see foo: bar"]);
        assert_eq!(c.trailers.len(), 0);
    }
}
