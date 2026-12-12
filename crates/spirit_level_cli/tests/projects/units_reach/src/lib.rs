//! A time a wrapper, a variant or a `Duration` constructor names fails every size tier; a doc comment or a
//! word outside the time core only warns.

use core::sync::atomic::AtomicU32;
use core::time::Duration;

pub enum Event {
    Timeout(u32),
}

pub struct Link {
    pub poll_ms: AtomicU32,
    pub wait: u64,
    /// How long a write may take, in ms.
    pub write: u32,
    pub bitrate: u32,
}

impl Link {
    pub fn pause(&self) -> Duration {
        Duration::from_secs(self.wait)
    }
}
