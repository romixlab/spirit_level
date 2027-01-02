//! `spl check`: run every lint the configuration enables, report the findings, apply the exact fixes

use crate::guidance;
use crate::progress::Display;
use crate::registry::{Registered, Run};
use crate::{DENIED, Format, NOT_RUN, ladder_candidates, lint_candidates, tier_candidates, today};
use clap::ValueEnum;
use clap_complete::engine::ArgValueCandidates;
use sl_core::Shard;
use std::path::PathBuf;
use vc_ui::{Exit, Paint};

#[derive(Clone, Copy, ValueEnum)]
enum GroupByArg {
    /// One group per lint (an adapter's tool rule makes its own)
    Lint,
    /// One group per crate
    Crate,
    /// One group per file
    File,
}

/// Check the project: run every lint its configuration enables
#[derive(clap::Parser)]
#[command(
    name = "check",
    display_order = 0,
    after_help = "Examples:\n  spl check\n  spl check --all --group-by crate\n  spl check --tier small --only cli ../other_repo\n  spl check --next\n  spl check --at big --only toolchain-pinned\n  spl check --format json --fix\n  spl check --allow-warn-not-run\n  spl check --only due-comments --show-due\n  spl check --path src/parser --path src/lib.rs\n  spl check --only cargo-wasm --shard 1/2 --save /tmp/wasm-1.json\n  spl check --with /tmp/wasm-1.json --with /tmp/wasm-2.json\n\nExit codes: 0 clean, 1 a denied finding, 2 a configuration or usage error, 3 an enabled lint could not run (a warn-level one not with --allow-warn-not-run)"
)]
pub(crate) struct Check {
    /// The project directory (cargo's search for the workspace root starts here)
    #[arg(default_value = ".")]
    path: PathBuf,
    /// A configuration file instead of `<root>/spirit_level.toml`
    #[arg(long)]
    config: Option<PathBuf>,
    /// Use shipped tiers or sets instead of a configuration file (repeat to combine)
    #[arg(long, add = ArgValueCandidates::new(tier_candidates))]
    tier: Vec<String>,
    /// Check at this ladder tier instead of the project's own, keeping its overrides and exceptions; a summary
    /// per lint comes first, and nothing is written to `spirit_level.toml`
    #[arg(long, value_name = "TIER", conflicts_with_all = ["tier", "next"], add = ArgValueCandidates::new(ladder_candidates))]
    at: Option<String>,
    /// Check at the ladder tier after the project's own (`--at` the next one)
    #[arg(long, conflicts_with = "tier")]
    next: bool,
    /// Only this lint or category (repeat for more)
    #[arg(long, add = ArgValueCandidates::new(lint_candidates))]
    only: Vec<String>,
    /// Report only what is found in this file or folder (repeat for more); every lint still reads the whole project,
    /// and `--fix` edits nothing else. Lists every place, as `--all` does
    #[arg(long = "path", value_name = "PATH")]
    paths: Vec<PathBuf>,
    /// Check only this share of the crates, such as 1/3: the first of three. Needs `--only` with lints that go crate by
    /// crate (cargo-no-std, cargo-wasm)
    #[arg(long, value_name = "N/M", requires = "only")]
    shard: Option<Shard>,
    /// Also write what the lints found to this file, for a later `--with` on the same commit
    #[arg(long, value_name = "FILE", conflicts_with_all = ["config", "tier", "at", "next", "fix", "with"])]
    save: Option<PathBuf>,
    /// Take in what an earlier run kept with `--save` (repeat for more): its lints do not run again, every other one
    /// does, and the report is that of one run over all of them
    #[arg(long, value_name = "FILE", conflicts_with_all = ["config", "tier", "at", "next", "fix", "only"])]
    with: Vec<PathBuf>,
    /// A linked ELF of the project's firmware, for the embedded lints that read it (repeat for several firmware crates)
    #[arg(long, value_name = "PATH")]
    elf: Vec<PathBuf>,
    /// Output for people or for machines
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
    /// Apply the exact fixes, then check again
    #[arg(long)]
    fix: bool,
    /// Also list findings allowed by waivers and exceptions
    #[arg(long)]
    show_allowed: bool,
    /// Also list every dated comment (`spirit-level: due(2027-01-31) ...`) with the days left (text output; JSON
    /// always has them)
    #[arg(long)]
    show_due: bool,
    /// List every place of a group, not the first 5 (text output; JSON always has every finding)
    #[arg(long, short = 'a')]
    all: bool,
    /// Group the findings by lint, crate or file (text output)
    #[arg(long, value_enum, default_value = "lint", value_name = "BY")]
    group_by: GroupByArg,
    /// Source excerpts per group, from its first places; 0 turns them off (text output)
    #[arg(long, default_value_t = 1, value_name = "N")]
    excerpts: usize,
    /// Show how long each analysis took
    #[arg(long)]
    timings: bool,
    /// Today's date for expiries (YYYY-MM-DD); default: the system clock
    #[arg(long, env = "SPIRIT_LEVEL_TODAY")]
    today: Option<String>,
    /// This run lands the branch: what is allowed while it is in work (a `FIXME`) fails here
    #[arg(long, env = "SPIRIT_LEVEL_LANDING")]
    landing: bool,
    /// Warn-level lints that cannot run (a tool, toolchain or target missing) are listed but do not fail the run;
    /// a deny-level lint that cannot run still fails it (exit 3)
    #[arg(long)]
    allow_warn_not_run: bool,
}

inventory::submit! { Registered::of::<Check>() }

impl Run for Check {
    fn run(self) -> Result<Exit, String> {
        check(self)
    }
}

fn check(a: Check) -> Result<Exit, String> {
    let Check {
        path,
        config,
        tier,
        at,
        next,
        only,
        paths,
        shard,
        save,
        with,
        elf,
        format,
        fix,
        show_allowed,
        show_due,
        all,
        group_by,
        excerpts,
        timings,
        today: t,
        landing,
        allow_warn_not_run,
    } = a;
    let mut opts = spirit_level::Options::new(today(t)?);
    opts.landing = landing;
    opts.config = config;
    opts.tiers = tier;
    opts.at = at
        .map(spirit_level::At::Tier)
        .or_else(|| next.then_some(spirit_level::At::Next));
    let shift = opts
        .at
        .as_ref()
        .map(|at| own_levels(&path, &opts, at))
        .transpose()?;
    opts.only = only;
    // the paths are the narrowing: nothing of them is left to `--all`
    let all = all || !paths.is_empty();
    opts.paths = paths;
    opts.shard = shard;
    opts.save = save;
    opts.with = with;
    for e in &elf {
        if !e.is_file() {
            return Err(format!("--elf {}: no such file", e.display()));
        }
        opts.elf
            .push(std::path::absolute(e).map_err(|err| format!("--elf {}: {err}", e.display()))?);
    }
    let json = matches!(format, Format::Json);
    let run = |title: &str| spirit_level::check(&path, &opts, &Display::new(title, json));
    let (project, mut report) = match run("spl check") {
        Ok(r) => r,
        Err(spirit_level::CheckError::Config(errs)) => {
            match format {
                Format::Text => eprint!("{}", sl_report::config_errors(&errs, Paint::stderr())),
                Format::Json => println!("{}", sl_report::config_errors_json(&errs)),
            }
            return Ok(Exit::BAD_ARGS);
        }
        Err(e) => return Err(e.to_string()),
    };
    if fix {
        let applied =
            sl_engine::fix::apply(&project.root, &report.diagnostics).map_err(|e| e.to_string())?;
        for (file, what) in &applied.applied {
            eprintln!("fixed {file}: {what}");
        }
        for (file, what) in &applied.skipped {
            eprintln!("not fixed (overlaps another fix, run again) {file}: {what}");
        }
        if !applied.applied.is_empty() {
            report = run("spl check after the fixes")
                .map_err(|e| e.to_string())?
                .1;
        }
    }
    if let (Some((s, own)), Format::Text) = (&shift, format) {
        print!(
            "{}",
            sl_report::shift_summary(
                &report,
                s.from,
                s.to,
                &|id| own.lint(id).level,
                Paint::stdout()
            )
        );
    }
    match format {
        Format::Text => {
            print!(
                "{}",
                sl_report::text(
                    &report,
                    &spirit_level::lints(),
                    sl_report::TextOptions {
                        show_allowed,
                        show_due,
                        timings,
                        all,
                        excerpts,
                        group_by: match group_by {
                            GroupByArg::Lint => sl_report::GroupBy::Lint,
                            GroupByArg::Crate => sl_report::GroupBy::Crate,
                            GroupByArg::File => sl_report::GroupBy::File,
                        },
                        paint: Paint::stdout(),
                        allow_warn_not_run,
                        ..sl_report::TextOptions::default()
                    }
                )
            );
            guidance::print(report.diagnostics.iter().any(|d| d.allowed.is_none()));
        }
        Format::Json => println!("{}", sl_report::json(&report)),
    }
    Ok(if report.failing() > 0 {
        DENIED
    } else if report.incomplete(allow_warn_not_run) {
        NOT_RUN
    } else {
        Exit::SUCCESS
    })
}

/// Where `--at` moves the project, and its configuration at its own tier
fn own_levels(
    path: &std::path::Path,
    opts: &spirit_level::Options,
    at: &spirit_level::At,
) -> Result<(spirit_level::Shift, sl_config::Config), String> {
    let project = sl_model::Project::load(path).map_err(|e| e.to_string())?;
    let own_opts = spirit_level::Options {
        at: None,
        ..opts.clone()
    };
    let own = spirit_level::config(&project, &own_opts).map_err(|e| e.to_string())?;
    let shift = spirit_level::shift(&own.extends, at).map_err(|e| e.to_string())?;
    Ok((shift, own))
}
