//! The [`Analysis`] trait and its [`Context`].
//!
//! ```
//! use sl_analysis::{Analysis, Context};
//! use sl_core::{Diagnostic, FixKind, LintMeta, Source};
//!
//! static NO_EMPTY: LintMeta = LintMeta {
//!     code: "M0099",
//!     id: "no-empty-workspace",
//!     category: "manifest",
//!     summary: "a workspace has at least one member",
//!     docs: "",
//!     params: &[],
//!     needs: &[],
//!     fix: FixKind::None,
//!     source: Source::Native,
//! };
//!
//! static LINTS: &[&LintMeta] = &[&NO_EMPTY];
//!
//! struct Members;
//! impl Analysis for Members {
//!     fn name(&self) -> &'static str { "members" }
//!     fn lints(&self) -> &'static [&'static LintMeta] { LINTS }
//!     fn run(&self, cx: &Context<'_>) {
//!         if cx.project.packages.is_empty() {
//!             cx.emit(Diagnostic::new("no-empty-workspace", "workspace", "the workspace has no members"));
//!         }
//!     }
//! }
//! ```

pub mod api;
pub mod comments;
pub mod crate_tree;
pub mod due;
pub mod marked;
pub mod syntax;

use sl_config::{Config, Map};
use sl_core::{Date, Diagnostic, LintMeta, Params, Shard};
use sl_model::{Package, Project, SourceFile};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// One analysis: a family of lints computed together (they share a parse, a graph, a tool run)
pub trait Analysis: Sync {
    /// A short name for reports and timings (`manifest`, `clippy`)
    fn name(&self) -> &'static str;
    /// The lints it reports
    fn lints(&self) -> &'static [&'static LintMeta];
    /// Those of its lints that go crate by crate and take the crates of a run from [`Context::share`], so a run can
    /// be split into shares (`--shard`)
    fn by_crate(&self) -> &'static [&'static str] {
        &[]
    }
    /// Emits its findings through `cx`. Called only when at least one of its lints is enabled and that lint's
    /// needs are met; [`Context::enabled`] says which
    fn run(&self, cx: &Context<'_>);
}

/// What an analysis sees during a run
pub struct Context<'a> {
    /// The project
    pub project: &'a Project,
    /// The resolved configuration
    pub config: &'a Config,
    /// Today, for anything dated (expiries are checked by the configuration already)
    pub today: Date,
    runnable: Vec<&'static str>,
    elf: &'a [PathBuf],
    landing: bool,
    shard: Option<Shard>,
    out: RefCell<Vec<Diagnostic>>,
    unrun: RefCell<Vec<Unrun>>,
    splits: RefCell<BTreeMap<String, Split>>,
}

/// A lint an analysis could not run after all, found out while running (a tool that failed, a toolchain or
/// target that is not installed); the engine reports it as not run, like a missing need
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unrun {
    /// The lint
    pub lint: String,
    /// What was missing, in the form of [`sl_core::Need::name`] (`tool:cargo-deny`, `toolchain:1.88`)
    pub need: String,
    /// Why, and what would provide it
    pub reason: String,
}

/// How a run over a share of the crates split them: the names of the crates of every share, in order
pub type Split = Vec<Vec<String>>;

/// What an analysis produced: its findings and the lints it could not run
#[derive(Debug, Default)]
pub struct Outcome {
    /// The findings
    pub diagnostics: Vec<Diagnostic>,
    /// The lints it could not run
    pub not_run: Vec<Unrun>,
    /// How it split the crates in a run over a share of them, by lint
    pub splits: BTreeMap<String, Split>,
}

impl<'a> Context<'a> {
    /// A context in which the lints `runnable` may report
    pub fn new(
        project: &'a Project,
        config: &'a Config,
        today: Date,
        runnable: Vec<&'static str>,
    ) -> Self {
        Context {
            project,
            config,
            today,
            runnable,
            elf: &[],
            landing: false,
            shard: None,
            out: RefCell::new(Vec::new()),
            unrun: RefCell::new(Vec::new()),
            splits: RefCell::new(BTreeMap::new()),
        }
    }

    /// The same context with the linked ELFs given for the run (`--elf`)
    pub fn with_elf(mut self, elf: &'a [PathBuf]) -> Self {
        self.elf = elf;
        self
    }

    /// The same context in a run that lands a branch (`--landing`), or not
    pub fn with_landing(mut self, landing: bool) -> Self {
        self.landing = landing;
        self
    }

    /// The same context in a run over one share of the crates (`--shard`), or over all of them
    pub fn with_shard(mut self, shard: Option<Shard>) -> Self {
        self.shard = shard;
        self
    }

    /// Those of `crates` this run checks for `lint`: all of them, or its share. For the lints of
    /// [`Analysis::by_crate`]; without the resolved graph the lint does not run.
    ///
    /// Crates that build about as many packages lie side by side, and the cuts follow that count: such crates build
    /// most of their dependencies with the same features, so a share builds less of what another one builds too
    pub fn share<'p>(&self, lint: &str, crates: Vec<&'p Package>) -> Vec<&'p Package> {
        let Some(shard) = self.shard else {
            return crates;
        };
        let graph = match self.project.resolve() {
            Ok(g) => g,
            Err(e) => {
                self.not_run(
                    lint,
                    "resolve",
                    format!("--shard needs the resolved graph: {e}"),
                );
                return Vec::new();
            }
        };
        let built = |name: &str| {
            let member = graph
                .packages
                .iter()
                .position(|p| p.member && p.name == name);
            member.map_or(0, |m| graph.member_graph(m, false).reached.len())
        };
        let mut weighed: Vec<(u64, &Package)> = crates
            .into_iter()
            .map(|k| (u64::try_from(built(&k.name)).unwrap_or(u64::MAX), k))
            .collect();
        weighed.sort_by(|a, b| (a.0, &a.1.name).cmp(&(b.0, &b.1.name)));
        let mut shares = shard.split(weighed);
        let names = |share: &Vec<&Package>| share.iter().map(|k| k.name.clone()).collect();
        let split = shares.iter().map(names).collect();
        self.splits.borrow_mut().insert(lint.to_owned(), split);
        shares.swap_remove(shard.index())
    }

    /// Whether this run lands a branch: a lint that allows something while the branch is in work reports it as a
    /// candidate in other runs, and at its level here
    pub fn landing(&self) -> bool {
        self.landing
    }

    /// The linked ELFs given for the run; lints that read them declare [`sl_core::Need::Elf`]
    pub fn elf(&self) -> &'a [PathBuf] {
        self.elf
    }

    /// Whether a lint runs in this run (enabled, its needs met, selected)
    pub fn enabled(&self, id: &str) -> bool {
        self.runnable.contains(&id)
    }

    /// A lint's parameters
    pub fn params(&self, id: &str) -> &Params {
        &self.config.lint(id).params
    }

    /// A lint's parameters for one crate (with the exceptions naming it)
    pub fn params_for(&self, id: &str, pkg: &Package) -> Params {
        self.config.params_for(id, &pkg.name)
    }

    /// The crate map; lints that need it declare [`sl_core::Need::Map`], so it is there when they run
    pub fn map(&self) -> Option<&'a Map> {
        self.config.map.as_ref()
    }

    /// Whether a crate is test code as a whole: the crate map puts it in a layer with `test = true`
    pub fn is_test_crate(&self, pkg: &Package) -> bool {
        self.map().is_some_and(|m| m.is_test_crate(&pkg.name))
    }

    /// Whether a file is test code: any file of a test crate ([`Context::is_test_crate`]), else a file under
    /// tests/, benches/ or examples/ or in a `#[cfg(test)]` module ([`Project::is_test_file`]). Lints that skip
    /// test code ask here
    pub fn is_test_file(&self, pkg: &Package, f: &SourceFile) -> bool {
        self.is_test_crate(pkg) || self.project.is_test_file(pkg, f)
    }

    /// Whether an `[[exclude]]` entry leaves out the member `name`. Its findings are dropped by the engine; an
    /// analysis asks only to spare the work, a tool run or a build of frozen code
    pub fn excluded(&self, name: &str) -> bool {
        self.config.excludes_crate(name)
    }

    /// The members an `[[exclude]]` entry leaves out, in the project's order
    pub fn excluded_members(&self) -> Vec<&'a str> {
        self.project
            .packages
            .iter()
            .filter(|p| self.config.excludes_crate(&p.name))
            .map(|p| p.name.as_str())
            .collect()
    }

    /// The packages (name, version) the checked members reach through normal and build edges and their own dev
    /// edges, when an `[[exclude]]` entry leaves a member out: a finding about a dependency outside it is about
    /// excluded code only. None when nothing is excluded, or the graph does not resolve
    pub fn checked_packages(&self) -> Option<std::collections::BTreeSet<(&'a str, &'a str)>> {
        if self.excluded_members().is_empty() {
            return None;
        }
        let res = self.project.resolve().ok()?;
        let mut out = std::collections::BTreeSet::new();
        for (i, rp) in res.packages.iter().enumerate() {
            if rp.member && !self.excluded(&rp.name) {
                for j in res.closure(i, true) {
                    let q = &res.packages[j];
                    out.insert((q.name.as_str(), q.version.as_str()));
                }
            }
        }
        Some(out)
    }

    /// `--exclude NAME` for each excluded member when the cargo arguments `args` run over the whole workspace
    /// (`--workspace`, `--all`); none otherwise, as cargo refuses `--exclude` without them
    pub fn cargo_excludes(&self, args: &[String]) -> Vec<String> {
        if !args.iter().any(|a| a == "--workspace" || a == "--all") {
            return Vec::new();
        }
        self.excluded_members()
            .into_iter()
            .flat_map(|n| ["--exclude".to_owned(), n.to_owned()])
            .collect()
    }

    /// Reports a finding; one of a lint that is not running is dropped, so an analysis may compute everything
    /// and emit freely
    pub fn emit(&self, d: Diagnostic) {
        if self.enabled(&d.lint) {
            self.out.borrow_mut().push(d);
        }
    }

    /// Reports that a running lint could not run after all; its findings are dropped, so a half-run lint never
    /// reports a partial result as the whole
    pub fn not_run(&self, lint: &str, need: impl Into<String>, reason: impl Into<String>) {
        if self.enabled(lint) && !self.unrun.borrow().iter().any(|s| s.lint == lint) {
            self.unrun.borrow_mut().push(Unrun {
                lint: lint.to_owned(),
                need: need.into(),
                reason: reason.into(),
            });
        }
    }

    /// Reports that every running lint of this analysis could not run after all (its tool failed)
    pub fn not_run_all(&self, need: &str, reason: &str) {
        for id in self.runnable.clone() {
            self.not_run(id, need, reason);
        }
    }

    /// The findings and the lints that could not run
    pub fn take(self) -> Outcome {
        let not_run = self.unrun.into_inner();
        let mut diagnostics = self.out.into_inner();
        diagnostics.retain(|d| !not_run.iter().any(|s| s.lint == d.lint));
        Outcome {
            diagnostics,
            not_run,
            splits: self.splits.into_inner(),
        }
    }
}

/// Declares a native lint's `static LintMeta`, its documentation read from `docs/<id>.md` of the calling crate.
/// The code comes first; it is the lint's row in `crates/spirit_level/codes.toml`.
///
/// ```ignore
/// sl_analysis::lint!(CRATE_LINES, "S0001", "crate-lines", "size", "a crate's src/ stays under its line limit",
///     params: [("max-lines", Int, "20000", "code lines above which a crate is reported")],
///     needs: [], fix: None);
/// ```
///
/// A parameter that takes one of a fixed set of strings lists them after `Choice`:
/// `("policy", Choice["branch", "tag"], "\"branch\"", "what a git dependency may name")`.
///
/// An adapter of an external tool names the tool, how it is used and, where the tool has one, the URL of its own
/// documentation of the check (the lint's page links it):
///
/// ```ignore
/// sl_analysis::lint!(DENY_BANS, "X0020", "deny-bans", "tools", "no banned crate, no duplicate version deny.toml refuses",
///     tool: ("cargo-deny", Executable, docs: "https://embarkstudios.github.io/cargo-deny/checks/bans/index.html"),
///     params: [], needs: [Need::Tool("cargo-deny")], fix: None);
/// ```
#[macro_export]
macro_rules! lint {
    ($name:ident, $code:literal, $id:literal, $cat:literal, $summary:literal, tool: ($tool:literal, $use:ident $(, docs: $docs:literal)?),
     params: [$(($p:literal, $k:ident $([$($c:literal),+ $(,)?])?, $d:literal, $doc:literal)),* $(,)?],
     needs: [$($need:expr),* $(,)?], fix: $fix:ident) => {
        #[doc = concat!("`", $code, "` `", $id, "`: ", $summary)]
        pub static $name: $crate::reexport::LintMeta = $crate::reexport::LintMeta {
            code: $code,
            id: $id,
            category: $cat,
            summary: $summary,
            docs: include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/", $id, ".md")),
            params: &[$($crate::reexport::ParamSpec {
                name: $p,
                kind: $crate::reexport::ParamKind::$k $((&[$($c),+]))?,
                default: $d,
                doc: $doc,
            }),*],
            needs: &[$($need),*],
            fix: $crate::reexport::FixKind::$fix,
            source: $crate::reexport::Source::Tool {
                name: $tool,
                r#use: $crate::reexport::ToolUse::$use,
                docs: $crate::tool_docs!($($docs)?),
            },
        };
    };
    ($name:ident, $code:literal, $id:literal, $cat:literal, $summary:literal,
     params: [$(($p:literal, $k:ident $([$($c:literal),+ $(,)?])?, $d:literal, $doc:literal)),* $(,)?],
     needs: [$($need:expr),* $(,)?], fix: $fix:ident) => {
        #[doc = concat!("`", $code, "` `", $id, "`: ", $summary)]
        pub static $name: $crate::reexport::LintMeta = $crate::reexport::LintMeta {
            code: $code,
            id: $id,
            category: $cat,
            summary: $summary,
            docs: include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/", $id, ".md")),
            params: &[$($crate::reexport::ParamSpec {
                name: $p,
                kind: $crate::reexport::ParamKind::$k $((&[$($c),+]))?,
                default: $d,
                doc: $doc,
            }),*],
            needs: &[$($need),*],
            fix: $crate::reexport::FixKind::$fix,
            source: $crate::reexport::Source::Native,
        };
    };
}

/// The optional `docs:` URL of a tool lint, for [`lint!`]
#[doc(hidden)]
#[macro_export]
macro_rules! tool_docs {
    () => {
        None
    };
    ($docs:literal) => {
        Some($docs)
    };
}

/// Paths the [`lint!`] macro uses
#[doc(hidden)]
pub mod reexport {
    pub use sl_core::{FixKind, LintMeta, ParamKind, ParamSpec, Source, ToolUse};
}
