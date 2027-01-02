//! The workspace the tests of the cargo lints run on.

use sl_analysis::Analysis;
use sl_config::{Config, Env};
use sl_core::{Date, Diagnostic};
use sl_engine::{RunOptions, all_lints};
use sl_model::Project;
use std::path::{Path, PathBuf};

const CRATES: [&str; 4] = ["alpha", "beta", "gamma", "delta"];

/// A workspace of four crates in the temporary directory, removed at the end
pub(crate) struct Workspace(pub(crate) PathBuf);

impl Drop for Workspace {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

impl Workspace {
    pub(crate) fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("sl_tool_cargo_{}_{name}", std::process::id()));
        std::fs::create_dir_all(&root).expect("a scratch folder");
        let ws = Self(root);
        ws.write("Cargo.toml", "[workspace]\nmembers = [\"alpha\", \"beta\", \"gamma\", \"delta\"]\nresolver = \"3\"\n");
        ws.write(
            "config/spirit_level.toml",
            "[lints.cargo-doc]\nlevel = \"deny\"\nreason = \"test\"\n\n[lints.cargo-msrv]\nlevel = \"deny\"\nreason = \"test\"\n",
        );
        for c in CRATES {
            ws.write(&format!("{c}/Cargo.toml"), &manifest(c));
        }
        ws.edit("first");
        ws
    }

    pub(crate) fn write(&self, rel: &str, text: &str) {
        let p = self.0.join(rel);
        std::fs::create_dir_all(p.parent().expect("a path under the root"))
            .expect("the folder is made");
        std::fs::write(p, text).expect("the file is written");
    }

    /// Gives every crate new source, so that cargo documents it again
    pub(crate) fn edit(&self, what: &str) {
        for c in CRATES {
            self.write(
                &format!("{c}/src/lib.rs"),
                &format!("//! The {what} text\n\n/// A type\npub struct Item;\n"),
            );
        }
    }

    /// Leaves the file every rustdoc run reads and extends as a stopped run would: cut short
    pub(crate) fn break_shared_file(&self) {
        let p = self.0.join("target/doc/src-files.js");
        assert!(p.is_file(), "rustdoc no longer writes {}", p.display());
        std::fs::write(p, "createSrcSidebar('[[\"al").expect("the file is cut");
    }

    pub(crate) fn lint(&self) -> Vec<Diagnostic> {
        lint(&self.0, "cargo-doc")
    }

    /// The folders left under target/spirit-level
    pub(crate) fn left_over(&self) -> Vec<PathBuf> {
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

/// Runs one lint on the project at `root`
pub(crate) fn lint(root: &Path, id: &str) -> Vec<Diagnostic> {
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
        only: vec![id.to_owned()],
        today,
        path: None,
        elf: Vec::new(),
        landing: false,
        shard: None,
        saved: sl_engine::Findings::default(),
    };
    let report = sl_engine::run(&project, &config, &analyses, &options, &sl_engine::Silent);
    assert!(report.not_run.is_empty(), "{:?}", report.not_run);
    report.diagnostics
}
