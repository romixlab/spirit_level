//! Typed positions and spans, and numbers that are no position or count.

use std::time::Duration;

pub struct Index<Of, T>(pub Of, pub T);
pub struct Slot;

pub struct Ring {
    pub head: Index<Slot, u8>,
    pub timeout_ms: u32,
    pub version: u8,
    pub flags: u32,
    pub poll: Duration,
    pub idle: Option<Duration>,
}

impl Ring {
    pub fn len(&self) -> usize {
        0
    }

    pub fn wait(&self, timeout: Duration) -> Duration {
        timeout.min(self.poll)
    }

    pub fn is_empty(&self) -> bool {
        true
    }
}
