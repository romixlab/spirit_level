//! Numbers `exact_units` has no storage for: `usize`, `isize` and `u128`.

pub struct Frame {
    pub payload_bytes: usize,
    pub skew_ms: isize,
    pub elapsed_ns: u128,
    pub limit_bytes: core::num::NonZeroUsize,
    pub queue_bytes: Option<usize>,
}

pub fn send(header_bytes: usize) {
    assert!(header_bytes <= 64);
}
