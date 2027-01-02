//! `spl check --only ... --shard ... --save` and `--with`: a run split into parts finds what one run finds.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const ROOT: &str = "[workspace]\nmembers = [\"crates/*\"]\nresolver = \"3\"\n";
const MAP: &str = "[map.layers]\ncore = { allow = [] }\n\n[map.crates]\na = { layer = \"core\", no_std = true }\nb = { layer = \"core\", no_std = true }\nc = { layer = \"core\", no_std = true }\nd = { layer = \"core\", no_std = true }\n";
const LEVELS: &str = "\n[lints.workspace-lints]\nlevel = \"deny\"\nreason = \"r\"\n\n[lints.waiver-unused]\nlevel = \"warn\"\nreason = \"r\"\n";

/// `b` does not build; `c` does not either, and a waiver allows it; the waiver of `d` allows nothing
const SOURCES: [(&str, &str); 4] = [
    ("a", "//! a\n"),
    ("b", "//! b\npub fn f() -> Missing {}\n"),
    (
        "c",
        "//! c\n// spirit-level: allow(cargo-no-std) the type comes later\npub fn f() -> Missing {}\n",
    ),
    (
        "d",
        "//! d\n// spirit-level: allow(cargo-no-std) nothing is wrong here\npub fn f() {}\n",
    ),
];

/// A committed workspace with four crates the map marks `no_std`, and a folder for saved results; removed on drop
struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

/// The target this compiler builds for: the one that is installed wherever the test runs
fn host() -> String {
    let o = Command::new("rustc")
        .arg("-vV")
        .output()
        .expect("rustc starts");
    let text = String::from_utf8(o.stdout).expect("rustc prints UTF-8");
    let host = text.lines().find_map(|l| l.strip_prefix("host: "));
    host.expect("rustc names its host").to_owned()
}

impl Repo {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sl_cli_parts_{}_{name}", std::process::id()));
        let r = Self(dir);
        r.write("p/Cargo.toml", ROOT);
        r.write("p/.gitignore", "target\nCargo.lock\n");
        let lint = format!(
            "\n[lints.cargo-no-std]\nlevel = \"deny\"\ntargets = [\"{}\"]\nreason = \"r\"\n",
            host()
        );
        r.write("p/spirit_level.toml", &[MAP, LEVELS, &lint].concat());
        for (krate, source) in SOURCES {
            r.write(
                &format!("p/crates/{krate}/Cargo.toml"),
                &format!(
                    "[package]\nname = \"{krate}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"
                ),
            );
            r.write(&format!("p/crates/{krate}/src/lib.rs"), source);
        }
        r.git(&["init", "-q", "-b", "main"]);
        r.git(&["add", "-A"]);
        r.git(&["commit", "-q", "-m", "initial"]);
        r
    }

    fn project(&self) -> PathBuf {
        self.0.join("p")
    }

    fn write(&self, p: &str, t: &str) {
        let f = self.0.join(p);
        std::fs::create_dir_all(f.parent().expect("a file path has a parent"))
            .expect("create the scratch directory");
        std::fs::write(f, t).expect("write a scratch file");
    }

    fn git(&self, args: &[&str]) {
        let o = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .current_dir(self.project())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .expect("git starts");
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    }

    fn check(&self, args: &[&str]) -> Output {
        crate::spl()
            .args(["check", "--format", "json"])
            .args(args)
            .current_dir(self.project())
            .env("SPIRIT_LEVEL_TODAY", "2026-11-13")
            .output()
            .expect("spl starts")
    }

    /// Runs one share of the crate-by-crate lint and keeps it; the file
    fn save(&self, shard: &str) -> String {
        let file = self.0.join(format!("{}.json", shard.replace('/', "of")));
        let file = path(&file);
        let o = self.check(&["--only", "cargo-no-std", "--shard", shard, "--save", &file]);
        assert!(matches!(o.status.code(), Some(0 | 1)), "{}", errors(&o));
        file
    }
}

fn path(p: &Path) -> String {
    p.to_str().expect("a UTF-8 path").to_owned()
}

fn errors(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// The report without its times
fn report(o: &Output) -> Value {
    let mut v: Value = serde_json::from_slice(&o.stdout).expect("a JSON report");
    let all = v.as_object_mut().expect("the report is an object");
    all.remove("timings").expect("the report has timings");
    v
}

/// How many findings of `lint` the report has, allowed ones apart
fn count(report: &Value, lint: &str) -> (usize, usize) {
    let all = report["diagnostics"].as_array().expect("findings");
    let (allowed, open): (Vec<&Value>, Vec<&Value>) = all
        .iter()
        .filter(|d| d["lint"] == lint)
        .partition(|d| d.get("allowed").is_some());
    (open.len(), allowed.len())
}

#[test]
fn the_parts_together_report_what_one_run_reports() {
    let r = Repo::new("whole");
    let whole = r.check(&[]);
    let want = report(&whole);
    assert_eq!(count(&want, "cargo-no-std"), (1, 1), "{want:#}");
    assert_eq!(count(&want, "workspace-lints"), (5, 0), "{want:#}");
    assert_eq!(count(&want, "waiver-unused"), (1, 0), "{want:#}");

    let (a, b) = (r.save("1/2"), r.save("2/2"));
    let joined = r.check(&["--with", &b, "--with", &a]);
    assert_eq!(report(&joined), want);
    assert_eq!(joined.status.code(), whole.status.code());
}

#[test]
fn a_lint_of_a_saved_result_does_not_run_again() {
    let r = Repo::new("once");
    let files = [r.save("1/2"), r.save("2/2")];
    std::fs::remove_dir_all(r.project().join("target")).expect("the shares built something");
    r.check(&["--with", &files[0], "--with", &files[1]]);
    assert!(!r.project().join("target").exists(), "nothing was built");
}

#[test]
fn results_that_do_not_fit_are_refused() {
    let r = Repo::new("refused");
    let (a, b) = (r.save("1/2"), r.save("2/2"));
    let refused = |args: &[&str], why: &str| {
        let o = r.check(args);
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert!(errors(&o).contains(why), "{args:?}: {}", errors(&o));
    };
    refused(&["--with", &a], "lack the share 2/2");
    refused(&["--with", &a, "--with", &b, "--with", &b], "twice");
    refused(&["--with", "no-such-file.json"], "no-such-file.json");
    let whole = ["--only", "workspace-lints", "--shard", "1/2"];
    refused(&whole, "workspace-lints does not go crate by crate");

    r.write("p/crates/a/src/lib.rs", "//! another a\n");
    refused(&["--with", &a, "--with", &b], "a saved result is about");
}

#[test]
fn a_part_fails_on_its_own_findings() {
    let r = Repo::new("fails");
    let codes = ["1/4", "2/4", "3/4", "4/4"]
        .map(|s| r.check(&["--only", "cargo-no-std", "--shard", s]))
        .map(|o| o.status.code());
    assert_eq!(codes, [Some(0), Some(1), Some(0), Some(0)]);
}
