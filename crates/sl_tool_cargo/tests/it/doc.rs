//! `cargo-doc` on a workspace of several crates whose documentation folder holds a broken shared file.

use crate::workspace::Workspace;
use sl_core::{Confidence, Diagnostic};
use std::path::PathBuf;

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
