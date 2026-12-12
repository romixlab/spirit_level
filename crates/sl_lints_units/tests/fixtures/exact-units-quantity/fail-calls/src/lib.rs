//! Numbers whose unit only a `Duration` constructor gives.

use core::time::Duration;

pub const POLL: u64 = 50;

pub struct Link {
    pub wait: u32,
}

impl Link {
    pub fn sleep(&self, n: u64) -> Duration {
        Duration::from_millis(n) + Duration::from_secs(u64::from(self.wait)) + Duration::from_micros(POLL)
    }
}
