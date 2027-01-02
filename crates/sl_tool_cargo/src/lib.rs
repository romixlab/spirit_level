//! Checks driven by cargo itself: the MSRV build, the `no_std` and wasm builds of the crates the map marks, and
//! `cargo doc` without warnings.
//!
//! Each runs cargo with `--message-format json` and reports the compiler's messages ([`sl_tools::cargo_json`]).
//! A build that fails without a compiler message in the project (a dependency that needs a newer compiler, a
//! resolver error) is one finding with the errors that name no place in it and cargo's error lines. A
//! toolchain or target that is not installed makes the lint not run, with the command that installs it. The builds
//! of other toolchains and targets go to their own target directories under `target/spirit-level/`, so they never
//! invalidate the normal build. An MSRV that is the project's own compiler is no other toolchain: its build stays in
//! the normal directory, where `cargo doc` finds it.

use sl_analysis::{Analysis, Context, lint};
use sl_core::{Confidence, Diagnostic, LintMeta, Need, Span};
use sl_model::Package;
use sl_tools::Output;
use sl_tools::cargo_json::{self, Message};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

lint!(CARGO_MSRV, "X0006", "cargo-msrv", "build", "every crate builds with the toolchain of its declared rust-version",
    tool: ("cargo", Executable, docs: "https://doc.rust-lang.org/cargo/reference/rust-version.html"),
    params: [("args", StrList, "[]", "more arguments to `cargo check` (features, targets)")],
    needs: [Need::Tool("cargo")], fix: None);
lint!(CARGO_NO_STD, "X0007", "cargo-no-std", "build", "every crate the map marks no_std builds for targets without std",
    tool: ("cargo", Executable, docs: "https://doc.rust-lang.org/reference/names/preludes.html#the-no_std-attribute"),
    params: [("targets", StrList, "[\"thumbv7em-none-eabihf\"]", "the targets without std each such crate builds for"),
             ("args", StrList, "[\"--no-default-features\"]", "more arguments to `cargo check`")],
    needs: [Need::Tool("cargo"), Need::Map], fix: None);
lint!(CARGO_WASM, "X0008", "cargo-wasm", "build", "every crate the map marks wasm builds for wasm32-unknown-unknown",
    tool: ("cargo", Executable, docs: "https://doc.rust-lang.org/rustc/platform-support/wasm32-unknown-unknown.html"),
    params: [("target", Str, "\"wasm32-unknown-unknown\"", "the wasm target"),
             ("args", StrList, "[]", "more arguments to `cargo check`")],
    needs: [Need::Tool("cargo"), Need::Map], fix: None);
lint!(CARGO_DOC, "X0005", "cargo-doc", "build", "cargo doc builds the workspace's documentation without a warning",
    tool: ("cargo", Executable, docs: "https://doc.rust-lang.org/cargo/commands/cargo-doc.html"),
    params: [("args", StrList, "[\"--workspace\", \"--no-deps\"]", "arguments to `cargo doc`")],
    needs: [Need::Tool("cargo")], fix: None);

/// The cargo checks
pub struct CargoChecks;

/// The registered instance
pub static CARGO_CHECKS: CargoChecks = CargoChecks;

static LINTS: &[&LintMeta] = &[&CARGO_MSRV, &CARGO_NO_STD, &CARGO_WASM, &CARGO_DOC];

impl Analysis for CargoChecks {
    fn name(&self) -> &'static str {
        "cargo"
    }

    fn lints(&self) -> &'static [&'static LintMeta] {
        LINTS
    }

    fn by_crate(&self) -> &'static [&'static str] {
        &["cargo-no-std", "cargo-wasm"]
    }

    fn run(&self, cx: &Context<'_>) {
        let Some(cargo) = sl_tools::find("cargo", None) else {
            cx.not_run_all("tool:cargo", "cargo is not on PATH");
            return;
        };
        let run = Runner { cx, cargo };
        if cx.enabled("cargo-msrv") {
            run.msrv();
        }
        if cx.enabled("cargo-no-std") {
            run.no_std();
        }
        if cx.enabled("cargo-wasm") {
            run.wasm();
        }
        if cx.enabled("cargo-doc") {
            run.doc();
        }
    }
}

struct Runner<'a, 'b> {
    cx: &'a Context<'b>,
    cargo: PathBuf,
}

/// What one cargo run gave
enum Run {
    /// It ran: its messages, and the error lines of a failed build
    Done(Vec<Message>, Option<String>),
    /// It could not run: need and reason
    NotRun(String, String),
}

impl Runner<'_, '_> {
    fn cargo(&self, args: &[String], toolchain: Option<&str>) -> Run {
        // rustup may be set to install a missing toolchain by itself: never download one behind the user's back
        let env: Vec<(&str, &str)> = toolchain
            .map(|t| vec![("RUSTUP_TOOLCHAIN", t), ("RUSTUP_AUTO_INSTALL", "0")])
            .unwrap_or_default();
        self.cargo_with(args, toolchain, &env)
    }

    fn cargo_with(&self, args: &[String], toolchain: Option<&str>, env: &[(&str, &str)]) -> Run {
        let argv: Vec<&str> = args.iter().map(String::as_str).collect();
        let out: Output = match sl_tools::run(&self.cargo, &argv, &self.cx.project.root, env) {
            Ok(o) => o,
            Err(e) => return Run::NotRun("run:cargo".into(), format!("cannot run cargo: {e}")),
        };
        if let Some(t) = toolchain
            && sl_tools::rustup::is_missing_toolchain(&out.stderr)
        {
            return Run::NotRun(
                format!("toolchain:{t}"),
                format!(
                    "the toolchain {t} is not installed: `rustup toolchain install {t} --profile minimal`"
                ),
            );
        }
        let msgs = cargo_json::parse(&out.stdout);
        let failed = msgs.success != Some(true);
        let errors = failed.then(|| cargo_errors(&out.stderr).unwrap_or_else(|| out.failure()));
        Run::Done(msgs.messages, errors)
    }

    /// Reports a run: compiler messages at `levels`, and a failed build without an error message as one finding
    fn report(
        &self,
        lint: &str,
        what: &str,
        run: Run,
        levels: &[&str],
        anchor: Span,
        krate: Option<&str>,
    ) {
        let cx = self.cx;
        let (msgs, errors) = match run {
            Run::Done(m, e) => (m, e),
            Run::NotRun(need, reason) => {
                cx.not_run(lint, need, reason);
                return;
            }
        };
        let mut reported = false;
        for m in msgs.iter().filter(|m| levels.contains(&m.level.as_str())) {
            let Some(span) = m.span_in(&cx.project.root) else {
                continue;
            };
            reported |= m.level == "error";
            let code = m
                .code
                .as_deref()
                .map_or(String::new(), |c| format!(" [{c}]"));
            let mut d = Diagnostic::new(
                lint,
                format!("{what}:{}", m.item()),
                format!("{what}: {}{code}", m.message),
            )
            .span(span)
            .help(
                m.help
                    .clone()
                    .unwrap_or_else(|| "fix the code the compiler points at".into()),
            );
            if let Some(p) = m.package(cx.project) {
                d = d.krate(&p.name);
            }
            cx.emit(d);
        }
        if let Some(e) = errors
            && !reported
        {
            let e = match unplaced_errors(&msgs, &cx.project.root) {
                Some(u) => format!("{u} | {e}"),
                None => e,
            };
            let mut d = Diagnostic::new(lint, format!("{what}:build"), format!("{what}: the build failed: {e}"))
                .span(anchor)
                .help("cargo's error says what is missing: a dependency that needs a newer compiler, a feature that pulls std, a target without a crate");
            if let Some(k) = krate {
                d = d.krate(k);
            }
            cx.emit(d);
        }
    }

    fn target_dir(&self, name: &str) -> String {
        self.cx
            .project
            .root
            .join("target/spirit-level")
            .join(name)
            .display()
            .to_string()
    }

    /// `cargo doc` in a target directory no other run uses, removed afterwards
    fn doc_in_new_folder(&self, args: &[String]) -> std::io::Result<Run> {
        let base = PathBuf::from(self.target_dir(""));
        std::fs::create_dir_all(&base)?;
        let mut n = 0_u32;
        let dir = loop {
            let dir = base.join(format!("doc-{}-{n}", std::process::id()));
            // creating it is the claim: two runs in one process never get the same one
            match std::fs::create_dir(&dir) {
                Ok(()) => break dir,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
                Err(e) => return Err(e),
            }
        };
        let run = self.cargo_with(args, None, &[("CARGO_TARGET_DIR", &dir.to_string_lossy())]);
        std::fs::remove_dir_all(&dir)?;
        Ok(run)
    }

    fn msrv(&self) {
        let p = self.cx.project;
        let mut by_version: BTreeMap<&str, Vec<&Package>> = BTreeMap::new();
        for pkg in p.packages.iter().filter(|k| !self.cx.excluded(&k.name)) {
            if let Some(v) = pkg.rust_version.as_deref() {
                by_version.entry(v).or_default().push(pkg);
            }
        }
        let extra = self.cx.params("cargo-msrv").list("args").to_vec();
        for (version, pkgs) in by_version {
            let mut args: Vec<String> =
                vec!["check".into(), "--message-format".into(), "json".into()];
            if !sl_tools::rustup::is_same_compiler(version, &p.root) {
                args.push("--target-dir".into());
                args.push(self.target_dir(&format!("msrv-{version}")));
            }
            for k in &pkgs {
                args.extend(["-p".into(), k.name.clone()]);
            }
            args.extend(extra.iter().cloned());
            let first = pkgs[0];
            let anchor = Span::new(
                p.root_manifest.rel.clone(),
                p.root_manifest
                    .line(&["workspace", "package", "rust-version"]),
            );
            let anchor = if anchor.line == 0 {
                first.manifest.span(&["package", "rust-version"])
            } else {
                anchor
            };
            if let Some((need, reason)) = self.wrong_toolchain(version) {
                self.cx.not_run("cargo-msrv", need, reason);
                return;
            }
            let run = self.cargo(&args, Some(version));
            let krate = (pkgs.len() == 1).then_some(first.name.as_str());
            self.report(
                "cargo-msrv",
                &format!("rust {version}"),
                run,
                &["error"],
                anchor,
                krate,
            );
        }
    }

    /// Why the toolchain `version` cannot be selected: need and reason
    fn wrong_toolchain(&self, version: &str) -> Option<(String, String)> {
        sl_tools::rustup::toolchain_missing(version, &self.cx.project.root)
            .map(|reason| (format!("toolchain:{version}"), reason))
    }

    /// The crates the map marks that this run checks for `lint`
    fn marked(&self, lint: &str, pick: fn(&sl_config::MapCrate) -> bool) -> Vec<&Package> {
        let Some(map) = self.cx.map() else {
            return Vec::new();
        };
        let marked = self
            .cx
            .project
            .packages
            .iter()
            .filter(|k| !self.cx.excluded(&k.name) && map.crates.get(&k.name).is_some_and(pick))
            .collect();
        self.cx.share(lint, marked)
    }

    fn map_anchor(&self, krate: &str) -> Span {
        self.cx.map().map_or_else(
            || Span::new("spirit_level.toml", 0),
            |m| {
                Span::new(
                    m.file.clone(),
                    m.crates.get(krate).map_or(m.line, |c| c.line),
                )
            },
        )
    }

    fn cross(&self, lint: &str, crates: &[&Package], targets: &[String], extra: &[String]) {
        if crates.is_empty() {
            return;
        }
        // without rustup (a distribution's toolchain) cargo says itself when a target is missing
        let installed = sl_tools::rustup::installed_targets(&self.cx.project.root);
        for t in targets {
            if let Some(i) = &installed
                && !i.contains(t)
            {
                self.cx.not_run(
                    lint,
                    format!("target:{t}"),
                    format!("the target {t} is not installed: `rustup target add {t}`"),
                );
                return;
            }
            for k in crates {
                let mut args: Vec<String> = vec![
                    "check".into(),
                    "--message-format".into(),
                    "json".into(),
                    "--target-dir".into(),
                    self.target_dir(lint),
                    "-p".into(),
                    k.name.clone(),
                    "--target".into(),
                    t.clone(),
                ];
                args.extend(extra.iter().cloned());
                let run = self.cargo(&args, None);
                self.report(
                    lint,
                    &format!("{} for {t}", k.name),
                    run,
                    &["error"],
                    self.map_anchor(&k.name),
                    Some(&k.name),
                );
            }
        }
    }

    fn no_std(&self) {
        let params = self.cx.params("cargo-no-std");
        let crates = self.marked("cargo-no-std", |c| c.no_std);
        self.cross(
            "cargo-no-std",
            &crates,
            params.list("targets"),
            params.list("args"),
        );
    }

    fn wasm(&self) {
        let params = self.cx.params("cargo-wasm");
        let crates = self.marked("cargo-wasm", |c| c.wasm);
        let target = vec![params.str("target").to_owned()];
        self.cross("cargo-wasm", &crates, &target, params.list("args"));
    }

    fn doc(&self) {
        let p = self.cx.project;
        let mut args: Vec<String> = vec!["doc".into(), "--message-format".into(), "json".into()];
        let extra = self.cx.params("cargo-doc").list("args");
        args.extend(extra.iter().cloned());
        args.extend(self.cx.cargo_excludes(extra));
        let anchor = Span::new(p.root_manifest.rel.clone(), 0);
        let mut run = self.cargo(&args, None);
        if let Run::Done(msgs, Some(_)) = &run
            && let Some(broken) = broken_doc_folder(msgs, &p.root)
        {
            run = match self.doc_in_new_folder(&args) {
                Ok(r) => r,
                Err(e) => Run::NotRun(
                    "folder:doc".into(),
                    format!("{broken}; no new folder for a retry under target/spirit-level: {e}"),
                ),
            };
            if matches!(run, Run::Done(_, None)) {
                self.cx.emit(
                    Diagnostic::new(
                        "cargo-doc",
                        "cargo doc:retry",
                        format!("cargo doc: {broken}; a retry in a new folder passed"),
                    )
                    .span(anchor.clone())
                    .confidence(Confidence::Candidate)
                    .help("the documentation is sound, a shared file in the folder is broken: remove target/doc, the next `cargo doc` writes it anew"),
                );
            }
        }
        self.report(
            "cargo-doc",
            "cargo doc",
            run,
            &["warning", "error"],
            anchor,
            None,
        );
    }
}

/// How many different errors a finding about a failed build quotes
const QUOTED_MAX: usize = 3;

/// The errors that name no place in the project (rustdoc's own, a dependency's), each once with its notes
fn unplaced_errors(msgs: &[Message], root: &Path) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    for m in msgs.iter().filter(|m| {
        m.level == "error" && m.span_in(root).is_none() && !m.message.starts_with("aborting due to")
    }) {
        let text = quoted(m, root);
        if !out.contains(&text) {
            out.push(text);
        }
    }
    let more = out.len().saturating_sub(QUOTED_MAX);
    out.truncate(QUOTED_MAX);
    if more > 0 {
        out.push(format!("{more} more"));
    }
    (!out.is_empty()).then(|| out.join(" | "))
}

/// A message with its notes in one line, paths relative to the project
fn quoted(m: &Message, root: &Path) -> String {
    let mut text = m.message.clone();
    for n in &m.notes {
        text.push_str("; ");
        text.push_str(n);
    }
    let text = text.replace(&format!("{}/", root.display()), "");
    text.lines().map(str::trim).collect::<Vec<_>>().join(" ")
}

/// What rustdoc said when it could not read or extend a file every crate's documentation shares (`src-files.js`,
/// `crates.js`, a trait's implementors): a run that was stopped, or another one at the same time, broke it
fn broken_doc_folder(msgs: &[Message], root: &Path) -> Option<String> {
    msgs.iter()
        .find(|m| {
            m.level == "error"
                && m.span.is_none()
                && m.message.starts_with("couldn't generate documentation")
        })
        .map(|m| quoted(m, root))
}

/// The `error:` lines cargo wrote to stderr (outside the JSON messages), with what follows each on the same
/// topic, in one line
fn cargo_errors(stderr: &str) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    let mut take = false;
    for l in stderr.lines() {
        if let Some(e) = l.strip_prefix("error: ") {
            out.push(e.trim().to_owned());
            take = true;
        } else if take && l.starts_with("  ") && !l.trim().is_empty() {
            if let Some(last) = out.last_mut() {
                last.push(' ');
                last.push_str(l.trim());
            }
        } else {
            take = false;
        }
    }
    (!out.is_empty()).then(|| out.join(" | "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolchain_missing() {
        assert!(sl_tools::rustup::is_missing_toolchain(include_str!(
            "../tests/samples/msrv-missing.txt"
        )));
        assert!(!sl_tools::rustup::is_missing_toolchain(
            "error: could not compile `x`"
        ));
    }

    #[test]
    fn errors_outside_json() {
        let e = cargo_errors(include_str!("../tests/samples/msrv-too-new.txt")).unwrap();
        assert!(e.contains("requires rustc"), "{e}");
    }

    #[test]
    fn rustdoc_warnings() {
        let m = cargo_json::parse(include_str!("../tests/samples/doc.jsonl"));
        let w: Vec<&Message> = m
            .messages
            .iter()
            .filter(|m| m.level == "warning" && m.span.is_some())
            .collect();
        assert_eq!(w.len(), 1);
        assert_eq!(
            w[0].code.as_deref(),
            Some("rustdoc::broken_intra_doc_links")
        );
        assert_eq!(m.success, Some(true));
    }
}
