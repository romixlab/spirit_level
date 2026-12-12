//! Typed quantities, and names that only look like units.

pub struct Millis<T>(pub T);

pub struct Config {
    pub timeout: Millis<u32>,
    pub retries: u8,
    pub sample_count: u32,
    pub slot_idx: u8,
    pub spec: u8,
    pub msg: u32,
    pub mode: u8,
    pub label: String,
}

/// # Safety
/// Called by the C side.
pub extern "C" fn on_tick(period_us: u32) -> u32 {
    period_us
}

pub fn lerp(v: f32, s: f32, c: u32) -> f32 {
    v * s + c as f32
}

pub fn edit_distance(a: &str, b: &str) -> usize {
    a.len().abs_diff(b.len())
}

/// Byte buffers hold bytes, not a quantity of them.
pub struct Frame {
    pub bytes: [u8; 8],
    pub payload_bytes: Vec<u8>,
    pub rx_bytes: Option<Vec<u8>>,
}

pub fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |a, b| a ^ b)
}

pub fn fill(bytes: &mut [u8]) -> &[u8] {
    bytes
}

/// Conversion factors between units: the bodies' lint reads them.
pub const MS_FROM_S: u32 = 1000;
pub const US_FROM_TICKS: u32 = 4;

/// A rate over something that is not a unit, and a unit per what is counted.
pub const BITS_PER_SAMPLE: u32 = 24;
pub const MV_PER_LSB: u32 = 805;

/// Typed values named without their unit; conversions name the unit they convert to.
pub struct Bytes;

pub struct Typed {
    pub retry_delay: Option<core::time::Duration>,
    pub rx_bytes: Bytes,
}

impl Typed {
    pub fn as_millis(&self) -> Millis<u64> {
        Millis(0)
    }
}
