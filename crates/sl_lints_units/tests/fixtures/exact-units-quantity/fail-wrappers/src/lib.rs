//! Numbers inside a wrapper the declaration names: an atomic, a `NonZero`, a range, a tuple, a `Result`.

use core::num::{NonZero, NonZeroU32};
use core::ops::Range;
use core::sync::atomic::AtomicU32;

pub struct Wrapped {
    pub poll_ms: AtomicU32,
    pub retry_delay_ms: Option<NonZeroU32>,
    pub window_us: Range<u64>,
    pub span_mm: (f32, f32),
    pub gap_s: NonZero<u16>,
}

pub fn read_timeout_ms() -> Result<u32, ()> {
    Ok(0)
}
