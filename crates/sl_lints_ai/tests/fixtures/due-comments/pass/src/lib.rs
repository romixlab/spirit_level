//! Fixture: today is 2026-11-13.
//! spirit-level: due(2026-01-01) an example in a doc comment

// spirit-level: due(2026-11-14) remove the 16-bit bundle, tomorrow
pub fn tomorrow() {}

/// Text in a string is no comment.
pub fn text() -> &'static str {
    "// spirit-level: due(2026-01-01) in a string"
}
