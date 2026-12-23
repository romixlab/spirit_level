//! Spans in a crate that wants them in few bytes.

use std::time::Duration;

pub struct Ring {
    pub poll: Duration,
}

pub fn wait(timeout: Duration) {
    drop(timeout);
}
