//! `spl commit-msg` as git's own commit-msg hook: the staged files judged with the message, for each way git makes
//! a commit; and the two ways out for a commit already pushed.
#![expect(
    clippy::let_underscore_must_use,
    reason = "a test removes its scratch directory as far as it can"
)]

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

const DENY: &str = "[lints.fix-without-test]\nlevel = \"deny\"\nreason = \"r\"\n\n[lints.commit-mixed-move]\nlevel = \"deny\"\nreason = \"r\"\n\n[lints.waiver-unused]\nlevel = \"deny\"\nreason = \"r\"\n\n[lints.waiver-invalid]\nlevel = \"deny\"\nreason = \"r\"\n";
const WARN: &str = "[lints.fix-without-test]\nlevel = \"warn\"\nreason = \"r\"\n";
const TRAILER: &str = "Spirit-Level: allow(fix-without-test) just check builds it";

/// A git repository with a one-crate project and the hook installed; removed on drop
struct Repo {
    dir: PathBuf,
    clock: AtomicU32,
}

impl Repo {
    /// The project committed on `main`, a branch `work` checked out
    fn new(name: &str, config: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sl_cli_hook_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let r = Self {
            dir,
            clock: AtomicU32::new(0),
        };
        r.write(
            "Cargo.toml",
            "[package]\nname = \"a\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n",
        );
        r.write("src/lib.rs", "//! a\n");
        r.write("spirit_level.toml", config);
        r.write(
            "hooks/commit-msg",
            "#!/bin/sh\nexec \"$SPL_BIN\" commit-msg \"$1\"\n",
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(
                r.dir.join("hooks/commit-msg"),
                std::fs::Permissions::from_mode(0o755),
            )
            .expect("make the hook executable");
        }
        r.ok(&["init", "-q", "-b", "main"]);
        r.ok(&["config", "core.hooksPath", "hooks"]);
        r.ok(&["add", "-A"]);
        r.ok(&["commit", "-q", "-m", "initial"]);
        r.ok(&["switch", "-q", "-c", "work"]);
        r
    }

    fn write(&self, p: &str, t: &str) {
        let f = self.dir.join(p);
        std::fs::create_dir_all(f.parent().expect("a file path has a parent"))
            .expect("create the scratch directory");
        std::fs::write(f, t).expect("write a scratch file");
    }

    /// Writes and stages a file
    fn stage(&self, p: &str, t: &str) {
        self.write(p, t);
        self.ok(&["add", p]);
    }

    /// Runs git with no user configuration, each call at a later author time
    fn git(&self, args: &[&str]) -> Output {
        let at = 1_790_000_000 + self.clock.fetch_add(1, Ordering::Relaxed);
        let mut cmd = Command::new("git");
        for k in ["GIT_DIR", "GIT_INDEX_FILE", "GIT_WORK_TREE"] {
            cmd.env_remove(k);
        }
        cmd.args(args)
            .current_dir(&self.dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "fixture")
            .env("GIT_AUTHOR_EMAIL", "fixture@example.org")
            .env("GIT_COMMITTER_NAME", "fixture")
            .env("GIT_COMMITTER_EMAIL", "fixture@example.org")
            .env("GIT_AUTHOR_DATE", format!("{at} +0000"))
            .env("GIT_COMMITTER_DATE", format!("{at} +0000"))
            .env("GIT_EDITOR", "true")
            .env("SPL_BIN", env!("CARGO_BIN_EXE_spl"))
            .env("SPL_USAGE_DIR", "off")
            .env("SPIRIT_LEVEL_TODAY", "2026-11-13")
            .env("NO_COLOR", "1")
            .output()
            .expect("git starts")
    }

    /// A git command that must work; its output
    fn ok(&self, args: &[&str]) -> String {
        let o = self.git(args);
        assert!(o.status.success(), "git {args:?}: {}", text(&o));
        text(&o)
    }

    /// A commit the hook must refuse; what it says
    fn refused(&self, args: &[&str]) -> String {
        let before = self.head();
        let o = self.git(args);
        let t = text(&o);
        assert!(!o.status.success(), "git {args:?} went through: {t}");
        assert!(t.contains("P0018") || t.contains("P0020"), "{t}");
        assert_eq!(self.head(), before, "a refused commit does not exist");
        t
    }

    /// A commit made past the hook, as one pushed before the hook judged it
    fn unhooked(&self, p: &str, t: &str, msg: &str) -> String {
        self.stage(p, t);
        self.ok(&["commit", "-q", "--no-verify", "-m", msg]);
        self.head()
    }

    fn head(&self) -> String {
        String::from_utf8_lossy(&self.git(&["rev-parse", "HEAD"]).stdout)
            .trim()
            .to_owned()
    }

    fn check(&self) -> (Option<i32>, String) {
        let o = crate::spl()
            .args([
                "check",
                "--only",
                "P0018",
                "--only",
                "P0020",
                "--only",
                "waiver-unused",
                "--only",
                "waiver-invalid",
            ])
            .current_dir(&self.dir)
            .env("SPIRIT_LEVEL_TODAY", "2026-11-13")
            .env("NO_COLOR", "1")
            .output()
            .expect("spl starts");
        (o.status.code(), text(&o))
    }

    fn denied(&self) -> String {
        let (code, t) = self.check();
        assert_eq!(code, Some(1), "{t}");
        t
    }

    fn passes(&self) -> String {
        let (code, t) = self.check();
        assert_eq!(code, Some(0), "{t}");
        t
    }

    fn waive(&self, config: &str, lint: &str, commit: &str) {
        self.write("spirit_level.toml", &format!("{config}\n[[commit-waivers]]\nlint = \"{lint}\"\ncommit = \"{commit}\"\nreason = \"just check is its test\"\n"));
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

const CODE: &str = "//! a\n\n/// One\npub fn one() {}\n";
const CODE_2: &str = "//! a\n\n/// Two\npub fn two() {}\n";
const TEST: &str = "#[test]\nfn one() {}\n";
const MOVED: &str = "//! Parsing.\n\nuse crate::lex::Token;\n\n/// Parses\npub fn parse(t: &[Token]) -> usize {\n    let mut n = 0;\n    for _ in t {\n        n += 1;\n    }\n    n\n}\n";

#[test]
fn a_fix_without_a_test_is_refused_with_the_ways_out() {
    let r = Repo::new("fix", DENY);
    r.stage("src/lib.rs", CODE);
    let t = r.refused(&["commit", "-m", "fix(a): build without alloc"]);
    for part in [
        "add a test",
        "Spirit-Level: allow(fix-without-test)",
        "just check",
        "feature",
        "manifest",
    ] {
        assert!(t.contains(part), "{part}: {t}");
    }
    // each way out, and the check agrees with the hook
    r.ok(&[
        "commit",
        "-q",
        "-m",
        &format!("fix(a): build without alloc\n\n{TRAILER}"),
    ]);
    r.stage("src/lib.rs", CODE_2);
    r.stage("tests/one.rs", TEST);
    r.ok(&["commit", "-q", "-m", "fix: two"]);
    r.stage("README.md", "a\n");
    r.ok(&["commit", "-q", "-m", "fix: a typo"]);
    r.passes();
}

#[test]
fn only_what_is_staged_counts() {
    let r = Repo::new("staged", DENY);
    r.stage("src/lib.rs", CODE);
    r.write("tests/one.rs", TEST);
    r.refused(&["commit", "-m", "fix: one"]);
}

#[test]
fn a_warning_stays_a_warning() {
    let r = Repo::new("warn", WARN);
    r.stage("src/lib.rs", CODE);
    let t = r.ok(&["commit", "-m", "fix: one"]);
    assert!(t.contains("P0018 fix-without-test"), "{t}");
}

#[test]
fn a_waiver_without_a_reason_or_a_use_is_refused() {
    let r = Repo::new("reason", DENY);
    r.stage("src/lib.rs", CODE);
    let t = r.refused(&[
        "commit",
        "-m",
        "fix: one\n\nSpirit-Level: allow(fix-without-test)",
    ]);
    assert!(t.contains("gives no reason"), "{t}");
    let o = r.git(&["commit", "-m", &format!("feat: one\n\n{TRAILER}")]);
    assert!(!o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("waiver-unused"), "{}", text(&o));
}

#[test]
fn a_mixed_move_is_refused_and_a_plain_one_passes() {
    let r = Repo::new("move", DENY);
    r.stage("src/parse.rs", MOVED);
    r.ok(&["commit", "-q", "-m", "feat: parse"]);
    r.ok(&["mv", "src/parse.rs", "src/syntax.rs"]);
    r.stage("src/syntax.rs", &MOVED.replace("n += 1", "n += 2"));
    let t = r.refused(&["commit", "-m", "refactor: move parse"]);
    assert!(t.contains("src/parse.rs moved to src/syntax.rs"), "{t}");
    assert!(
        t.contains("Spirit-Level: allow(commit-mixed-move)"),
        "the trailer: {t}"
    );
    r.stage("src/syntax.rs", &MOVED.replace("crate::lex", "crate::l"));
    r.ok(&["commit", "-q", "-m", "refactor: move parse"]);
    r.passes();
}

#[test]
fn the_first_commit_of_a_repository_is_judged() {
    let r = Repo::new("root", DENY);
    r.ok(&["switch", "-q", "--orphan", "fresh"]);
    r.ok(&["checkout", "main", "--", "hooks", "spirit_level.toml"]);
    r.stage("src/lib.rs", CODE);
    let o = r.git(&["commit", "-m", "fix: one"]);
    assert!(!o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("P0018"), "{}", text(&o));
}

/// The amended commit is judged whole, against its parent: not only what the amend stages
#[test]
fn amend_judges_the_whole_commit() {
    let r = Repo::new("amend", DENY);
    r.unhooked("src/lib.rs", CODE, "fix: one");
    r.refused(&["commit", "--amend", "-m", "fix: one better"]);
    r.stage("README.md", "a\n");
    r.refused(&["commit", "--amend", "--no-edit"]);
    r.stage("tests/one.rs", TEST);
    r.ok(&["commit", "-q", "--amend", "--no-edit"]);
    // the test is in the commit already: more code amended into it needs no second one
    r.stage("src/lib.rs", CODE_2);
    r.ok(&["commit", "-q", "--amend", "--no-edit"]);
    r.ok(&["config", "alias.again", "commit --amend --no-edit"]);
    r.stage("src/lib.rs", CODE);
    r.ok(&["again"]);
    // a new commit on top does not borrow it
    r.stage("src/lib.rs", CODE_2);
    r.refused(&["commit", "-m", "fix: two"]);
    r.passes();
}

#[test]
fn commit_all_is_judged_by_its_own_index() {
    let r = Repo::new("all", DENY);
    r.write("src/lib.rs", CODE);
    r.refused(&["commit", "-a", "-m", "fix: one"]);
    r.stage("tests/one.rs", "");
    r.write("tests/one.rs", TEST);
    r.ok(&["commit", "-q", "-a", "-m", "fix: one"]);
}

/// A commit with paths leaves the rest of the index out, so a test staged beside it is not in it
#[test]
fn a_commit_with_paths_is_judged_by_its_own_index() {
    let r = Repo::new("paths", DENY);
    r.write("src/lib.rs", CODE);
    r.stage("tests/one.rs", TEST);
    r.refused(&["commit", "-m", "fix: one", "src/lib.rs"]);
    r.ok(&[
        "commit",
        "-q",
        "-m",
        "fix: one",
        "src/lib.rs",
        "tests/one.rs",
    ]);
}

/// git runs a hook at the top of the worktree with a relative index; the project may sit below it
#[test]
fn a_project_below_the_top_and_a_linked_worktree_are_judged() {
    let r = Repo::new("below", DENY);
    r.ok(&["rm", "-q", "--cached", "spirit_level.toml"]);
    std::fs::remove_file(r.dir.join("spirit_level.toml")).expect("move the configuration");
    r.stage("sub/spirit_level.toml", DENY);
    r.stage(
        "hooks/commit-msg",
        "#!/bin/sh\nm=\"$PWD/$1\"; case \"$1\" in /*|?:*) m=$1;; esac\ncd sub && exec \"$SPL_BIN\" commit-msg \"$m\"\n",
    );
    r.ok(&["commit", "-q", "-m", "chore: move the project"]);
    r.stage("sub/src/lib.rs", CODE);
    r.refused(&["commit", "-m", "fix: one"]);
    r.stage("sub/src/lib.rs", CODE);
    r.stage("sub/tests/one.rs", TEST);
    r.ok(&["commit", "-q", "-m", "fix: one"]);

    let r = Repo::new("linked", DENY);
    r.ok(&["worktree", "add", "-q", "-b", "side", "side"]);
    r.write("side/src/lib.rs", CODE);
    r.ok(&["-C", "side", "add", "-A"]);
    let o = r.git(&["-C", "side", "commit", "-m", "fix: one"]);
    assert!(!o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("P0018"), "{}", text(&o));
}

/// A merge is no commit of the branch: `spl check` leaves it out and so does the hook
#[test]
fn a_merge_is_left_out() {
    let r = Repo::new("merge", DENY);
    r.unhooked("src/lib.rs", CODE, "feat: one");
    r.ok(&["switch", "-q", "main"]);
    r.unhooked("README.md", "a\n", "docs: a");
    r.ok(&["merge", "-q", "--no-ff", "-m", "fix: merge work", "work"]);
    r.ok(&["commit", "-q", "--amend", "-m", "fix: merge the work"]);
    // a conflict, ended by `git commit`
    r.unhooked("src/lib.rs", CODE_2, "feat: two");
    r.ok(&["switch", "-q", "work"]);
    r.unhooked("src/lib.rs", "//! b\n", "feat: b");
    let o = r.git(&["merge", "-q", "main"]);
    assert!(!o.status.success(), "a conflict: {}", text(&o));
    r.stage("src/lib.rs", CODE);
    r.ok(&["commit", "-q", "-m", "fix: merge main"]);
}

#[test]
fn a_revert_is_no_fix_until_its_message_says_so() {
    let r = Repo::new("revert", DENY);
    let bad = r.unhooked("src/lib.rs", CODE, "feat: one");
    r.ok(&["revert", "--no-edit", "HEAD"]);
    r.ok(&["revert", "--no-edit", "HEAD"]);
    r.ok(&["revert", "--no-commit", "HEAD"]);
    r.refused(&["commit", "-m", &format!("Take one out\n\nFixes: {bad}")]);
    r.ok(&["commit", "-q", "-m", "Revert \"feat: one\""]);
}

#[test]
fn a_cherry_pick_ended_by_hand_is_judged() {
    let r = Repo::new("pick", DENY);
    r.unhooked("src/lib.rs", CODE, "fix: one");
    r.ok(&["switch", "-q", "-c", "other", "main"]);
    // git itself runs no commit-msg hook for a pick without conflicts
    r.ok(&["cherry-pick", "work"]);
    r.denied();
    r.ok(&["reset", "-q", "--hard", "main"]);
    r.unhooked("src/lib.rs", CODE_2, "feat: two");
    let o = r.git(&["cherry-pick", "work"]);
    assert!(!o.status.success(), "a conflict: {}", text(&o));
    r.stage("src/lib.rs", CODE);
    r.refused(&["commit", "-m", "fix: one"]);
    r.stage("tests/one.rs", TEST);
    r.ok(&["commit", "-q", "-m", "fix: one"]);
}

/// A reword and an edit in a rebase amend the picked commit, which is judged against its own parent
#[test]
fn a_rebase_judges_each_commit_by_its_own_parent() {
    let r = Repo::new("rebase", DENY);
    r.stage("src/lib.rs", CODE);
    r.stage("tests/one.rs", TEST);
    r.ok(&["commit", "-q", "-m", "fix: one"]);
    r.unhooked("README.md", "a\n", "docs: a");
    let todo = |verb: &str| format!("sequence.editor=sed -i.bak -e '1s/^pick/{verb}/'");
    let base = ["rebase", "-q", "-i", "main"];
    let start = |verb: &str| {
        let set = todo(verb);
        r.git(&[&["-c", set.as_str()][..], &base[..]].concat())
    };
    // reworded with its test in it: the amend stages nothing new, and passes
    let o = start("reword");
    assert!(o.status.success(), "{}", text(&o));
    // edited: the test taken out of the stopped commit
    let o = start("edit");
    assert!(o.status.success(), "{}", text(&o));
    r.ok(&["rm", "-q", "tests/one.rs"]);
    r.refused(&["commit", "--amend", "--no-edit"]);
    r.stage("tests/one.rs", TEST);
    r.ok(&["commit", "-q", "--amend", "--no-edit"]);
    r.ok(&["rebase", "--continue"]);
    r.passes();
}

/// `git commit -v` leaves the diff below a scissors line: it is no part of the message
#[test]
fn a_verbose_commit_is_judged_by_its_message() {
    let r = Repo::new("verbose", DENY);
    r.stage("src/lib.rs", CODE);
    r.ok(&[
        "commit",
        "-q",
        "-v",
        "-e",
        "-m",
        &format!("fix: one\n\n{TRAILER}"),
    ]);
}

#[test]
fn a_commit_waiver_covers_its_commit_and_lint_only() {
    let r = Repo::new("waiver", DENY);
    let one = r.unhooked("src/lib.rs", CODE, "fix: one");
    let t = r.denied();
    assert!(t.contains("[[commit-waivers]]"), "{t}");
    assert!(t.contains("Test-For: "), "{t}");
    for commit in [&one[..12], &one[..], &one.to_uppercase()[..20]] {
        r.waive(DENY, "fix-without-test", commit);
        let t = r.passes();
        assert!(t.contains("1 allowed"), "{t}");
    }
    r.waive(DENY, "P0018", &one[..12]);
    r.passes();
    // another lint's waiver of the commit does not hold it, and is unused
    r.waive(DENY, "commit-mixed-move", &one[..12]);
    let t = r.denied();
    assert!(t.contains("P0018"), "{t}");
    assert!(t.contains("waiver-unused"), "{t}");
    // another commit is still refused
    r.waive(DENY, "fix-without-test", &one[..12]);
    let two = r.unhooked("src/lib.rs", CODE_2, "fix: two");
    let t = r.denied();
    assert!(t.contains(&two[..12]) && !t.contains(&one[..12]), "{t}");
}

#[test]
fn a_commit_waiver_is_unused_once_landed_or_unknown() {
    let r = Repo::new("unused", DENY);
    let one = r.unhooked("src/lib.rs", CODE, "fix: one");
    r.ok(&["branch", "-f", "main", "work"]);
    r.waive(DENY, "fix-without-test", &one[..12]);
    // a warning whatever the level: the waiver lands with its commit, and must not fail the base branch
    let t = r.passes();
    assert!(
        t.contains("waiver-unused") && t.contains("the base already has"),
        "{t}"
    );
    assert!(t.contains("spirit_level.toml:"), "{t}");
    r.waive(DENY, "fix-without-test", "0123456789ab");
    let t = r.passes();
    assert!(
        t.contains("waiver-unused") && t.contains("no commit"),
        "{t}"
    );
}

#[test]
fn a_commit_waiver_written_wrong_is_an_error_in_the_file() {
    let r = Repo::new("wrong", DENY);
    let entry = |lint: &str, commit: &str, reason: &str| {
        r.write(
            "spirit_level.toml",
            &format!(
                "{DENY}\n[[commit-waivers]]\nlint = \"{lint}\"\ncommit = \"{commit}\"\n{reason}"
            ),
        );
        let (code, t) = r.check();
        assert_eq!(code, Some(2), "{t}");
        assert!(t.contains("spirit_level.toml:"), "{t}");
        t
    };
    let why = "reason = \"r\"\n";
    let hash = "0123456789ab";
    assert!(entry("fix-without-test", hash, "").contains("needs a reason"));
    assert!(entry("fix-without-test", &hash[..11], why).contains("12"));
    assert!(entry("fix-without-test", "work-branch-x", why).contains("hex"));
    assert!(entry("fix-without-tests", hash, why).contains("unknown lint"));
    assert!(entry("crate-lines", hash, why).contains("commits"));
}

#[test]
fn a_later_commit_carries_the_test_of_a_pushed_fix() {
    let r = Repo::new("later", DENY);
    let one = r.unhooked("src/lib.rs", CODE, "fix: one");
    let two = r.unhooked("src/lib.rs", CODE_2, "fix: two");
    // the hook refuses a trailer that would not count
    r.stage("README.md", "a\n");
    let named = format!("docs: a\n\nTest-For: {}", &one[..12]);
    let t = r.refused(&["commit", "-m", &named]);
    assert!(t.contains("adds no test"), "{t}");
    r.stage("tests/one.rs", TEST);
    let t = r.refused(&["commit", "-m", "test: one\n\nTest-For: 0123456789ab"]);
    assert!(t.contains("names no commit"), "{t}");
    r.refused(&[
        "commit",
        "-m",
        &format!("test: one\n\nTest-For: {}", &one[..7]),
    ]);
    // one commit may carry the tests of several
    r.ok(&[
        "commit",
        "-q",
        "-m",
        &format!(
            "test: one and two\n\nTest-For: {} (\"fix: one\")\nTest-For: {two}",
            &one[..12]
        ),
    ]);
    r.passes();
}

#[test]
fn a_test_on_another_branch_does_not_count() {
    let r = Repo::new("elsewhere", DENY);
    let one = r.unhooked("src/lib.rs", CODE, "fix: one");
    r.ok(&["switch", "-q", "-c", "other", "main"]);
    r.stage("tests/one.rs", TEST);
    let msg = format!("test: one\n\nTest-For: {}", &one[..12]);
    let t = r.refused(&["commit", "-m", &msg]);
    assert!(t.contains("not an earlier commit of this branch"), "{t}");
    r.ok(&["commit", "-q", "--no-verify", "-m", &msg]);
    let t = r.denied();
    assert!(t.contains("not an earlier commit of this branch"), "{t}");
    r.ok(&["switch", "-q", "work"]);
    r.denied();
}

/// A pushed trailer cannot be taken back: a test that comes later does not make it unused
#[test]
fn a_waived_fix_may_still_get_its_test() {
    let r = Repo::new("both", DENY);
    let one = r.unhooked("src/lib.rs", CODE, &format!("fix: one\n\n{TRAILER}"));
    r.stage("tests/one.rs", TEST);
    r.ok(&[
        "commit",
        "-q",
        "-m",
        &format!("test: one\n\nTest-For: {}", &one[..12]),
    ]);
    r.passes();
}
