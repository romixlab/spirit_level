//! `spl baseline write` and `spl baseline prune`: the committed file of known findings

use crate::guidance;
use crate::progress::Display;
use crate::registry::{Registered, Run};
use crate::{lint_candidates, today};
use clap::{Args, Subcommand};
use clap_complete::engine::ArgValueCandidates;
use sl_core::Expiry;
use sl_engine::baseline::{Baseline, Entry, FILE};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use vc_ui::Exit;

const WRITE_HELP: &str = "Examples:
  spl baseline write --reason \"findings from before the time core went to deny\" --expires 2027-06-30
  spl baseline write --only exact-units-quantity --reason \"untyped time\" --expires v0.14.0
  spl baseline write --add --reason \"the poll API keeps its millisecond fields until 0.14\" --expires 2027-03-31

The file only shrinks: a second write needs --add, and each entry it adds carries its own reason.";

const PRUNE_HELP: &str = "Examples:
  spl baseline prune

An entry stays while its finding is there, expired or not, and while its lint is not enabled or cannot run.";

/// The baseline: known findings, reported at warn at most, so only new ones fail the run
#[derive(clap::Parser)]
#[command(name = "baseline", display_order = 15)]
pub(crate) struct BaselineCmd {
    #[command(subcommand)]
    cmd: Cmd,
}

inventory::submit! { Registered::of::<BaselineCmd>() }

impl Run for BaselineCmd {
    fn run(self) -> Result<Exit, String> {
        match self.cmd {
            Cmd::Write(a) => write(a),
            Cmd::Prune(a) => prune(&a),
        }
    }
}

#[derive(Subcommand)]
enum Cmd {
    /// Record the project's findings in `spirit_level.baseline.toml`; with --add, only those it does not know yet
    #[command(after_help = WRITE_HELP)]
    Write(WriteArgs),
    /// Drop the entries no finding matches any more
    #[command(after_help = PRUNE_HELP)]
    Prune(Common),
}

#[derive(Args)]
struct Common {
    /// The project directory (cargo's search for the workspace root starts here)
    #[arg(default_value = ".")]
    path: PathBuf,
    /// A configuration file instead of `<root>/spirit_level.toml`
    #[arg(long)]
    config: Option<PathBuf>,
    /// Today's date for expiries (YYYY-MM-DD); default: the system clock
    #[arg(long, env = "SPIRIT_LEVEL_TODAY")]
    today: Option<String>,
}

#[derive(Args)]
struct WriteArgs {
    #[command(flatten)]
    common: Common,
    /// Why the findings are recorded instead of fixed
    #[arg(long)]
    reason: String,
    /// When the entries stop holding: a date (2027-06-30) or a release of the project (v0.14.0)
    #[arg(long)]
    expires: String,
    /// Add the findings the existing baseline does not know, each with --reason as its own
    #[arg(long)]
    add: bool,
    /// Only this lint or category (repeat for more)
    #[arg(long, add = ArgValueCandidates::new(lint_candidates))]
    only: Vec<String>,
}

/// The project's findings: its root, its version and the report of a check
fn findings(
    c: &Common,
    only: Vec<String>,
) -> Result<(sl_model::Project, sl_engine::Report), String> {
    let mut opts = spirit_level::Options::new(today(c.today.clone())?);
    opts.config.clone_from(&c.config);
    opts.only = only;
    spirit_level::check(&c.path, &opts, &Display::new("spl baseline", false))
        .map_err(|e| e.to_string())
}

/// The baseline under `root`, None when there is none; an error when it cannot be read whole
fn load(root: &Path) -> Result<Option<Baseline>, String> {
    let lints = spirit_level::lints();
    let resolve = |name: &str| lints.iter().find(|m| m.is(name)).map(|m| m.id);
    let (b, problems) = Baseline::load(root, &resolve);
    if problems.is_empty() {
        return Ok(b);
    }
    let lines: Vec<String> = problems
        .iter()
        .map(|p| format!("{}:{}: {}", p.file, p.line, p.message))
        .collect();
    Err(format!(
        "the baseline cannot be read whole; correct it first:\n{}",
        lines.join("\n")
    ))
}

fn save(root: &Path, b: &Baseline) -> Result<(), String> {
    std::fs::write(root.join(FILE), b.render()).map_err(|e| format!("{FILE}: {e}"))
}

/// `--expires`: a date or a release of the project, not passed yet
fn expiry(s: &str, project: &sl_model::Project, today: sl_core::Date) -> Result<Expiry, String> {
    let expires = Expiry::parse(s).ok_or_else(|| {
        format!("--expires {s}: neither a date (2027-06-30) nor a release (v0.14.0)")
    })?;
    if let Expiry::Version(_) = expires
        && project.version.is_none()
    {
        return Err(format!(
            "--expires {expires}: the project has no version ([workspace.package] or [package] version)"
        ));
    }
    if expires.expired(today, project.version) {
        return Err(format!("--expires {expires}: that has passed already"));
    }
    Ok(expires)
}

fn write(a: WriteArgs) -> Result<Exit, String> {
    let reason = a.reason.trim();
    if reason.is_empty() {
        return Err("--reason is empty: say why the findings are recorded instead of fixed".into());
    }
    let (project, report) = findings(&a.common, a.only)?;
    let expires = expiry(&a.expires, &project, today(a.common.today.clone())?)?;
    let existing = load(&project.root)?;
    let (b, written) = match (existing, a.add) {
        (Some(_), false) => {
            return Err(format!(
                "{FILE} exists, and it only shrinks: `spl baseline prune` drops the fixed findings, `spl baseline write --add` adds new ones with their reason"
            ));
        }
        (None, true) => {
            return Err(format!("no {FILE} to add to: write it without --add"));
        }
        (None, false) => {
            let b = Baseline::of(&report.diagnostics, reason.to_owned(), expires);
            let n = b.entries.len();
            (b, n)
        }
        (Some(mut b), true) => {
            let added = b.add(&report.diagnostics, reason, expires);
            for e in &added {
                eprintln!("added {}", e.describe());
            }
            (b, added.len())
        }
    };
    if a.add && written == 0 {
        eprintln!("no new finding: {FILE} is unchanged");
        return Ok(Exit::SUCCESS);
    }
    save(&project.root, &b)?;
    eprintln!(
        "{FILE}: {written} {} {}",
        if written == 1 { "entry" } else { "entries" },
        if a.add { "added" } else { "written" }
    );
    guidance::print(written > 0);
    Ok(Exit::SUCCESS)
}

fn prune(c: &Common) -> Result<Exit, String> {
    let (project, report) = findings(c, Vec::new())?;
    let Some(b) = load(&project.root)? else {
        return Err(format!("no {FILE}: nothing to prune"));
    };
    let ran: BTreeSet<String> = report.ran.iter().cloned().collect();
    let (kept, dropped) = b.prune(&report.diagnostics, &ran);
    for e in &dropped {
        eprintln!("dropped {}", entry_place(e));
    }
    if dropped.is_empty() {
        eprintln!("every entry still matches a finding: {FILE} is unchanged");
        return Ok(Exit::SUCCESS);
    }
    save(&project.root, &kept)?;
    eprintln!(
        "{FILE}: {} dropped, {} left",
        dropped.len(),
        kept.entries.len()
    );
    Ok(Exit::SUCCESS)
}

/// An entry as `prune` names it: its line and key
fn entry_place(e: &Entry) -> String {
    format!("{FILE}:{} {}", e.line, e.describe())
}
