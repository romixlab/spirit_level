//! The commit a commit-msg hook is asked about: what git will make its parent.
//!
//! git passes the hook the message alone. The staged files are in the index git names in `GIT_INDEX_FILE` (another
//! one for `git commit -a` and for a commit with paths), a merge has `MERGE_HEAD`, and an amend shows only in the
//! command line of the `git commit` that runs the hook.

use sl_model::git::{commit_hash, git};
use std::path::{Path, PathBuf};

/// The processes looked through between the hook and its `git commit`: a hook manager adds a few
const ANCESTORS_MAX: usize = 32;

/// Where the files of the commit are read
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Pending {
    /// The top of the worktree, which git's relative `GIT_INDEX_FILE` starts from
    pub(crate) top: PathBuf,
    /// The commit that will be its parent, or the empty tree for the first commit
    pub(crate) parent: String,
}

/// The commit being made in the worktree around `dir`
pub(crate) enum Making {
    /// `dir` is in no git worktree: only the message can be judged
    NoRepository,
    /// A merge, which the commit lints leave out
    Merge,
    /// A commit with one parent, or the first one
    Commit(Pending),
}

/// What is being committed in the worktree around `dir`
pub(crate) fn find(dir: &Path) -> Result<Making, String> {
    let Ok(top) = git(dir, &["rev-parse", "--show-toplevel"]) else {
        return Ok(Making::NoRepository);
    };
    let top = PathBuf::from(top.trim_end_matches(['\n', '\r']));
    let commit = |parent: String| {
        Ok(Making::Commit(Pending {
            top: top.clone(),
            parent,
        }))
    };
    let empty_tree = || {
        git(&top, &["hash-object", "-t", "tree", "--stdin"])
            .map(|h| h.trim().to_owned())
            .map_err(|e| format!("the empty tree: {e}"))
    };
    if commit_hash(&top, "MERGE_HEAD").is_some() {
        return Ok(Making::Merge);
    }
    let Some(head) = commit_hash(&top, "HEAD") else {
        return commit(empty_tree()?);
    };
    if !amends(&top) {
        return commit(head);
    }
    if commit_hash(&top, "HEAD^2").is_some() {
        return Ok(Making::Merge);
    }
    match commit_hash(&top, "HEAD^") {
        Some(p) => commit(p),
        None => commit(empty_tree()?),
    }
}

/// Whether the `git commit` that runs this hook amends HEAD. Where its command line cannot be read, the author git
/// gives the hook decides: an amend keeps HEAD's name, address and time
fn amends(top: &Path) -> bool {
    committing().unwrap_or_else(|| {
        let var = |k: &str| std::env::var(k).ok();
        let (Some(name), Some(mail), Some(date)) = (
            var("GIT_AUTHOR_NAME"),
            var("GIT_AUTHOR_EMAIL"),
            var("GIT_AUTHOR_DATE"),
        ) else {
            return false;
        };
        git(
            top,
            &["log", "-1", "--date=raw", "--format=%an%n%ae%n%ad", "HEAD"],
        )
        .is_ok_and(|head| head.trim_end() == same_author(&name, &mail, &date))
    })
}

/// The author as `git log --date=raw --format=%an%n%ae%n%ad` prints it, from the variables git gives a hook
fn same_author(name: &str, mail: &str, date: &str) -> String {
    format!("{name}\n{mail}\n{}", date.trim_start_matches('@'))
}

/// Whether the closest `git commit` above this process amends; None when there is none or it cannot be read
fn committing() -> Option<bool> {
    let mut pid = std::process::id();
    for _ in 0..ANCESTORS_MAX {
        let (parent, args) = process(pid)?;
        if let Some(amend) = commit_args(&args) {
            return Some(amend);
        }
        pid = parent;
    }
    None
}

/// Whether the arguments are those of a `git commit`, and whether it amends
fn commit_args(args: &[String]) -> Option<bool> {
    let (program, rest) = args.split_first()?;
    if Path::new(program).file_stem()? != "git" {
        return None;
    }
    let at = rest.iter().position(|a| a == "commit")?;
    Some(
        rest[at + 1..]
            .iter()
            .take_while(|a| *a != "--")
            // git takes any prefix of a long option that names it alone
            .any(|a| a.len() >= "--am".len() && "--amend".starts_with(a.as_str())),
    )
}

/// The parent and the command line of a process, from /proc
#[cfg(target_os = "linux")]
fn process(pid: u32) -> Option<(u32, Vec<String>)> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let parent = status
        .lines()
        .find_map(|l| l.strip_prefix("PPid:"))?
        .trim()
        .parse()
        .ok()?;
    let args = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let args = args
        .split(|b| *b == 0)
        .map(|a| String::from_utf8_lossy(a).into_owned())
        .collect();
    Some((parent, args))
}

/// The parent and the command line of a process, from ps, which joins the arguments with spaces
#[cfg(all(unix, not(target_os = "linux")))]
fn process(pid: u32) -> Option<(u32, Vec<String>)> {
    let out = std::process::Command::new("ps")
        .args(["-ww", "-o", "ppid=,args=", "-p", &pid.to_string()])
        .output()
        .ok()?;
    let line = String::from_utf8_lossy(&out.stdout).into_owned();
    let mut words = line.split_whitespace().map(str::to_owned);
    let parent = words.next()?.parse().ok()?;
    Some((parent, words.collect()))
}

/// No command line is read here: the author decides
#[cfg(not(unix))]
fn process(_pid: u32) -> Option<(u32, Vec<String>)> {
    None
}

#[cfg(test)]
mod tests {
    use super::{commit_args, same_author};

    #[test]
    fn an_amend_is_read_from_the_command_line() {
        let read = |line: &str| {
            let args: Vec<String> = line.split(' ').map(str::to_owned).collect();
            commit_args(&args)
        };
        assert_eq!(read("git commit -m x"), Some(false));
        assert_eq!(
            read("/usr/lib/git-core/git commit --amend --no-edit"),
            Some(true)
        );
        assert_eq!(read("git -C dir commit -q --am"), Some(true));
        assert_eq!(read("git commit --all --author=a"), Some(false));
        assert_eq!(read("git commit -m x -- --amend"), Some(false));
        assert_eq!(read("git rebase --continue"), None);
        assert_eq!(read("/bin/sh .git/hooks/commit-msg commit"), None);
    }

    #[test]
    fn the_author_git_gives_a_hook_reads_as_the_log_prints_it() {
        assert_eq!(
            same_author("A B", "a@example.org", "@1790000000 +0200"),
            "A B\na@example.org\n1790000000 +0200"
        );
    }
}
