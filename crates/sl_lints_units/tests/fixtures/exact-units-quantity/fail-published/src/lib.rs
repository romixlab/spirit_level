//! A published crate: time takes `core::time::Duration`, as exact_units is not on crates.io.

pub struct Config {
    pub timeout_ms: u32,
    pub retry_delay: Option<u64>,
    pub now_us: u64,
    pub vbat_mv: u16,
}
