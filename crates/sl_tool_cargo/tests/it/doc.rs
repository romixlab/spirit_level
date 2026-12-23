//! `cargo-doc` on a workspace of several crates whose documentation folder holds a broken shared file.

use sl_analysis::Analysis;
use sl_config::{Config, Env};
use sl_core::{Confidence, Date, Diagnostic};
use sl_engine::{RunOptions, all_lints};
use sl_model::Project;
use std::path::{Path, PathBuf};

const CRATES: [&str; 4] = ["alpha", "beta", "gamma", "delta"];

/// A workspace in the temporary directory, removed at the end
struct Workspace(PathBuf);

impl Drop for Workspace {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

impl Workspace {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("sl_tool_cargo_{}_{name}", std::process::id()));
        std::fs::create_dir_all(&root).expect("a scratch folder");
        let ws = Self(root);
        ws.write("Cargo.toml", "[workspace]\nmembers = [\"alpha\", \"beta\", \"gamma\", \"delta\"]\nresolver = \"3\"\n");
        ws.write(
            "config/spirit_level.toml",
            "[lints.cargo-doc]\nlevel = \"deny\"\nreason = \"test\"\n",
        );
        for c in CRATES {
            ws.write(&format!("{c}/Cargo.toml"), &manifest(c));
        }
        ws.edit("first");
        ws
    }

    fn write(&self, rel: &str, text: &str) {
        let p = self.0.join(rel);
        std::fs::create_dir_all(p.parent().expect("a path under the root"))
            .expect("the folder is made");
        std::fs::write(p, text).expect("the file is written");
    }

    /// Gives every crate new source, so that cargo documents it again
    fn edit(&self, what: &str) {
        for c in CRATES {
            self.write(
                &format!("{c}/src/lib.rs"),
                &format!("//! The {what} text\n\n/// A type\npub struct Item;\n"),
            );
        }
    }

    /// Leaves the file every rustdoc run reads and extends as a stopped run would: cut short
    fn break_shared_file(&self) {
        let p = self.0.join("target/doc/src-files.js");
        assert!(p.is_file(), "rustdoc no longer writes {}", p.display());
        std::fs::write(p, "createSrcSidebar('[[\"al").expect("the file is cut");
    }

    fn lint(&self) -> Vec<Diagnostic> {
        lint(&self.0)
    }

    /// The folders left under target/spirit-level
    fn left_over(&self) -> Vec<PathBuf> {
        std::fs::read_dir(self.0.join("target/spirit-level"))
            .into_iter()
            .flatten()
            .map(|e| e.expect("a folder entry").path())
            .collect()
    }
}

fn manifest(name: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n")
}

fn lint(root: &Path) -> Vec<Diagnostic> {
    let today = Date::parse(sl_testkit::TODAY).expect("a date");
    let project = Project::load(root).expect("the project loads");
    let analyses: [&dyn Analysis; 1] = [&sl_tool_cargo::CARGO_CHECKS];
    let lints = all_lints(&analyses);
    let none = |_: &str| None;
    let env = Env {
        lints: &lints,
        tier: &none,
        today,
        version: None,
        ladder: &[],
    };
    let config = Config::load(root, Some(&root.join("config/spirit_level.toml")), &env)
        .expect("the configuration loads");
    let options = RunOptions {
        only: vec!["cargo-doc".to_owned()],
        today,
        path: None,
        elf: Vec::new(),
        landing: false,
    };
    let report = sl_engine::run(&project, &config, &analyses, &options, &sl_engine::Silent);
    assert!(report.not_run.is_empty(), "{:?}", report.not_run);
    report.diagnostics
}

fn assert_retried(found: &[Diagnostic]) {
    let [d] = found else {
        panic!("one finding that names the retry: {found:?}");
    };
    assert_eq!(d.confidence, Confidence::Candidate, "{d:?}");
    assert!(
        d.message.contains("target/doc/src-files.js"),
        "{}",
        d.message
    );
    assert!(
        d.message.contains("a retry in a new folder passed"),
        "{}",
        d.message
    );
}

#[test]
fn a_broken_shared_file_is_retried_and_said() {
    let ws = Workspace::new("broken");
    assert_eq!(ws.lint(), []);
    ws.break_shared_file();
    ws.edit("second");
    assert_retried(&ws.lint());
    assert_eq!(ws.left_over(), Vec::<PathBuf>::new());
}

#[test]
fn two_runs_at_once_do_not_break_each_other() {
    let ws = Workspace::new("twice");
    let both = || {
        std::thread::scope(|s| {
            let other = s.spawn(|| ws.lint());
            (ws.lint(), other.join().unwrap())
        })
    };
    assert_eq!(both(), (vec![], vec![]));
    ws.break_shared_file();
    ws.edit("second");
    let (a, b) = both();
    assert_retried(&a);
    assert_retried(&b);
    assert_eq!(ws.left_over(), Vec::<PathBuf>::new());
}

#[test]
fn a_failure_without_a_place_quotes_rustdoc() {
    let ws = Workspace::new("quoted");
    ws.write(
        ".cargo/config.toml",
        "[build]\nrustdocflags = [\"--theme\", \"no_such_theme.css\"]\n",
    );
    let found = ws.lint();
    let [d] = found.as_slice() else {
        panic!("one finding: {found:?}");
    };
    assert_eq!(d.confidence, Confidence::Certain);
    assert!(d.message.contains("no_such_theme.css"), "{}", d.message);
}
