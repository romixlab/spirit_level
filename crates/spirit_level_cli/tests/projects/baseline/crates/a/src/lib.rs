//! A crate with untyped time: some of it known to the baseline, some new.

/// How the client waits
pub struct Config {
    /// Known: the baseline records it
    pub timeout_ms: u32,
    /// Known: the test fixes it, and its entry becomes unused
    pub delay_ms: u32,
    /// Known once, but its entry has expired
    pub period_secs: u32,
}

/// New: no entry records it
pub fn poll(interval_ms: u32) -> u32 {
    interval_ms
}
