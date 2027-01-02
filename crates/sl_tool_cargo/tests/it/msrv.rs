//! `cargo-msrv` where the declared rust-version is the project's own toolchain, and where it is another one.

use crate::workspace::{Workspace, lint};
use std::process::Command;

/// The version of the compiler this test was built with, which rustup has installed
fn own_version() -> String {
    let o = Command::new("rustc")
        .arg("-V")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("rustc starts");
    let text = String::from_utf8(o.stdout).expect("rustc prints UTF-8");
    let version = text.split_whitespace().nth(1).expect("a version");
    version.to_owned()
}

fn with_rust_version(name: &str, version: &str) -> Workspace {
    let ws = Workspace::new(name);
    ws.write(
        "rust-toolchain.toml",
        &format!("[toolchain]\nchannel = \"{}\"\n", own_version()),
    );
    ws.write(
        "alpha/Cargo.toml",
        &format!(
            "[package]\nname = \"alpha\"\nversion = \"0.1.0\"\nedition = \"2024\"\nrust-version = \"{version}\"\n"
        ),
    );
    ws
}

#[test]
fn the_projects_own_compiler_builds_in_the_normal_folder() {
    let ws = with_rust_version("same", &own_version());
    assert_eq!(lint(&ws.0, "cargo-msrv"), []);
    assert!(
        !ws.0.join("target/spirit-level").exists(),
        "built a second time"
    );
    ws.write("alpha/src/lib.rs", "//! alpha\npub fn f() -> Missing {}\n");
    assert!(
        !lint(&ws.0, "cargo-msrv").is_empty(),
        "an error is still found"
    );
}
