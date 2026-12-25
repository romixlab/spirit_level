//! `spl commit-msg FILE`: the commit lints that need no history, on one commit before it exists: its message
//! (`commit-subject-length`, `commit-body-lines`, `commit-tested-line`) and the staged files with it
//! (`fix-without-test`, `commit-mixed-move`). No cargo metadata: a commit-msg hook can run it on every commit, fast.
//! `commit-prose` (filler, narration, emoji) and `fixes-tag` stay in `spl check`.

use crate::pending::{self, Making, Pending};
use crate::registry::{Registered, Run};
use sl_config::{Config, Env};
use sl_core::{Diagnostic, Params};
use sl_model::git::Commit;
use std::path::{Path, PathBuf};
use vc_ui::Exit;

/// Check a commit before it exists: its message, and the staged files with it
///
/// For git's commit-msg hook. In a git worktree the staged files are judged with the message, as `spl check` judges
/// the commit later; a merge is judged by its message alone.
#[derive(clap::Parser)]
#[command(
    name = "commit-msg",
    display_order = 14,
    after_help = "Examples:\n  spl commit-msg .git/COMMIT_EDITMSG\n\nExit codes: 0 clean, or no spirit_level.toml above the working directory; 1 a denied finding; 2 a configuration error, or the staged files cannot be read"
)]
pub(crate) struct CommitMsg {
    /// The file holding the proposed commit message (git's own commit-msg hook passes it as `$1`)
    file: PathBuf,
    /// Today's date for expiries (YYYY-MM-DD); default: the system clock
    #[arg(long, env = "SPIRIT_LEVEL_TODAY")]
    today: Option<String>,
}

inventory::submit! { Registered::of::<CommitMsg>() }

impl Run for CommitMsg {
    fn run(self) -> Result<Exit, String> {
        commit_msg(&self.file, self.today)
    }
}

/// A commit, for a message that is not one yet: `file()` reads `commit:workdir` in a finding
const PENDING: &str = "workdir";

/// How a message-only lint builds its finding from the message and its parameters
type MessageCheck = fn(&Commit, &Params) -> Option<Diagnostic>;

/// Each message-only lint's id and its check
const MESSAGE_CHECKS: &[(&str, MessageCheck)] = &[
    ("commit-subject-length", |c, p| {
        sl_lints_prose::subject_diagnostic(c, p.count("max-chars"))
    }),
    ("commit-body-lines", |c, p| {
        sl_lints_prose::body_diagnostic(c, p.count("max-lines"))
    }),
    ("commit-tested-line", |c, p| {
        sl_lints_prose::tested_diagnostic(c, p.str("trailer"))
    }),
];

/// How a lint judges the staged files with the message
type StagedCheck = fn(&Commit, &Pending, &Config) -> Result<Vec<Diagnostic>, String>;

/// Each lint of the staged files, its id and its check
const STAGED_CHECKS: &[(&str, StagedCheck)] = &[
    ("fix-without-test", |c, p, cfg| {
        sl_lints_prose::staged_fix_diagnostics(
            &p.top,
            c,
            &p.parent,
            &cfg.lint("fix-without-test").params,
            &cfg.lint("fixes-tag").params,
        )
    }),
    ("commit-mixed-move", |c, p, cfg| {
        sl_lints_prose::staged_move_diagnostics(
            &p.top,
            c,
            &p.parent,
            &cfg.lint("commit-mixed-move").params,
        )
    }),
];

/// `spirit_level.toml` at `dir` or the closest ancestor that has one
fn find_root(dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .find(|d| d.join(sl_config::FILE).is_file())
        .map(Path::to_owned)
}

/// What ends the message of `git commit -v`, after the comment character: the diff below it is not part of it
const SCISSORS: &str = " ------------------------ >8 ------------------------";

/// Strips what follows git's scissors line, and git's own comment lines (`#`, the default `core.commentChar`): present when the message still carries
/// the editor's template (`cleanup=strip`), absent from one written with `-m`/`-F` (`cleanup=whitespace`)
fn strip_comments(text: &str) -> String {
    text.lines()
        .take_while(|l| !l.ends_with(SCISSORS))
        .filter(|l| !l.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// What the project's lints find in the commit being made in the worktree around `cwd`, waived findings left out
fn judge(
    commit: &Commit,
    cwd: &Path,
    config: &Config,
    env: &Env<'_>,
) -> Result<Vec<Diagnostic>, String> {
    let mut judged = Vec::new();
    let mut diagnostics = Vec::new();
    for &(id, check) in MESSAGE_CHECKS {
        if config.enabled(id) {
            judged.push(id);
            diagnostics.extend(check(commit, &config.lint(id).params));
        }
    }
    if let Making::Commit(p) = pending::find(cwd)? {
        for &(id, check) in STAGED_CHECKS {
            if config.enabled(id) {
                judged.push(id);
                let found = check(commit, &p, config);
                diagnostics.extend(found.map_err(|e| format!("{id}: the staged files: {e}"))?);
            }
        }
    }
    let mut found = sl_engine::judge_message(commit, diagnostics, &judged, config, env);
    found.retain(|d| d.allowed.is_none());
    Ok(found)
}

fn commit_msg(file: &Path, today: Option<String>) -> Result<Exit, String> {
    let cwd = std::env::current_dir().map_err(|e| format!("the working directory: {e}"))?;
    let Some(root) = find_root(&cwd) else {
        return Ok(Exit::SUCCESS);
    };
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let Some(commit) = sl_model::git::parse(PENDING, &strip_comments(&text)) else {
        return Ok(Exit::SUCCESS);
    };
    let lints = spirit_level::lints();
    let version = sl_model::project::manifest_version(&root);
    let env = Env {
        lints: &lints,
        tier: &spirit_level::tier,
        today: crate::today(today)?,
        version,
        ladder: spirit_level::LADDER,
    };
    let config = Config::load(&root, None, &env).map_err(|errs| {
        errs.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    let diagnostics = judge(&commit, &cwd, &config, &env)?;
    for d in &diagnostics {
        let code = spirit_level::lint(&d.lint).map_or_else(String::new, |m| m.code.to_owned());
        println!("{code} {}: {}", d.lint, d.message);
        if let Some(h) = &d.help {
            println!("  {h}");
        }
    }
    if diagnostics.iter().any(Diagnostic::fails) {
        Ok(crate::DENIED)
    } else {
        Ok(Exit::SUCCESS)
    }
}
