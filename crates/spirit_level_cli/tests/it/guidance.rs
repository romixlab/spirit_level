//! How to treat findings: after the text report and after `spl baseline write` when stdout is a pipe, never at a
//! terminal (a pseudo-terminal here) nor in JSON.

use crate::progress::pty;
use crate::projects::copy;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The first words of the guidance
const GUIDANCE: &str = "A finding marks code that can be better";

fn project() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/sample_workspace")
}

/// `spl check` of the sample workspace with one lint
fn check(lint: &str, extra: &[&str]) -> Command {
    let mut cmd = crate::spl();
    cmd.arg("check")
        .arg(project())
        .args(["--only", lint])
        .args(extra)
        .env("SPIRIT_LEVEL_TODAY", "2026-11-13")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null());
    cmd
}

fn piped(mut cmd: Command) -> String {
    let out = cmd.output().expect("run spl");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn a_piped_run_with_findings_ends_with_the_guidance() {
    let out = piped(check("workspace-lints", &[]));
    let (report, guidance) = out.split_once(GUIDANCE).expect("the guidance");
    assert!(report.contains("failed: 1 lints ran"), "{out}");
    assert_eq!(guidance.lines().count(), 3, "{out}");

    let json = piped(check("workspace-lints", &["--format", "json"]));
    assert!(!json.contains(GUIDANCE), "{json}");
    serde_json::from_str::<serde_json::Value>(&json).expect("JSON alone");
}

#[test]
fn a_clean_piped_run_has_no_guidance() {
    let out = piped(check("crate-cycles", &[]));
    assert!(out.starts_with("ok: 1 lints ran"), "{out}");
    assert!(!out.contains(GUIDANCE), "{out}");
}

#[test]
fn a_run_at_a_terminal_has_no_guidance() {
    let (controller, terminal) = pty();
    let mut cmd = check("workspace-lints", &["--progress", "never"]);
    let mut child = cmd.stdout(terminal).spawn().expect("run spl");
    // closes the parent's copy of the terminal side, so the read ends once spl exits
    drop(cmd);
    let mut seen = Vec::new();
    let end = std::fs::File::from(controller).read_to_end(&mut seen);
    child.wait().expect("wait for spl");
    let shown = String::from_utf8_lossy(&seen);
    // Linux ends a pseudo-terminal with EIO, not end of file
    assert!(shown.contains("failed: 1 lints ran"), "{end:?} {shown}");
    assert!(!shown.contains(GUIDANCE), "{shown}");
}

#[test]
fn baseline_write_prints_the_guidance_when_it_records_findings() {
    let dir = copy("baseline", "guidance");
    std::fs::remove_file(dir.join("spirit_level.baseline.toml")).expect("remove the baseline");
    let write = |extra: &[&str]| {
        let mut cmd = crate::spl();
        cmd.args([
            "baseline",
            "write",
            "--reason",
            "old",
            "--expires",
            "2027-06-30",
        ])
        .args(extra)
        .current_dir(&*dir)
        .env("SPIRIT_LEVEL_TODAY", "2026-11-13");
        piped(cmd)
    };
    let recorded = write(&[]);
    assert!(recorded.contains(GUIDANCE), "{recorded}");
    // nothing new to add, so nothing to say about it
    assert_eq!(write(&["--add"]), "");
}
