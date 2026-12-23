//! Fixture: today is 2026-11-13.

// spirit-level: due(2026-11-13) remove the 16-bit bundle, P2646#23dec-0544
/// Due today.
pub fn today() {}

pub fn late() {} // spirit-level: due(2026-11-12) remove it, one day late

// spirit-level: due(2027-02-30) no such day
pub fn impossible() {}

// spirit-level: due(2027-01-06)
pub fn without_text() {}

// spirit-level: due 2027-01-06 remove it
pub fn malformed() {}
