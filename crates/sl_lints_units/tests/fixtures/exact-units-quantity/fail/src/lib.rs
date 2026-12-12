//! Quantities in plain numbers.

pub struct Config {
    pub timeout_ms: u32,
    pub vbat_mv: Option<u16>,
    /// Fan duty, 0 to 100.
    pub fan_duty_pct: u8,
    pub latency_ms_max: u64,
    pub voltage: u16,
    pub gain: f32,
    pub offsets_ppm: [i32; 4],
}

pub const SAMPLE_RATE_KHZ: u32 = 48;

pub fn set_delay(delay_us: u32) -> u32 {
    delay_us
}

pub fn temperature_c() -> i16 {
    25
}

pub trait Clock {
    fn now_ms(&self) -> u64;
}

pub struct Rtc;

impl Clock for Rtc {
    fn now_ms(&self) -> u64 {
        0
    }
}

/// Rates: the unit is the quotient, not the unit at the end.
pub struct Link {
    pub tx_bytes_per_s: u32,
    pub kib_per_ms: u32,
    pub samples_per_s: u32,
    pub step_per_s_max: u16,
}

/// Points in time, and spans whose name mentions one.
pub struct Log {
    pub now_ms: u64,
    pub created_at_s: u32,
    pub ts_us: u64,
    pub deadline: u32,
    pub started_min: u16,
    pub now_latency_ms: u32,
}

/// Lists of numbers that are not bytes stay numbers.
pub struct Trace {
    pub times_ms: Vec<u32>,
    pub levels_mv: [i16; 4],
}

pub struct Millis<T>(pub T);

/// Typed values whose names repeat the unit the type holds.
pub struct Typed {
    pub timeout_ms: Millis<u32>,
    pub retry_delay_s: Option<core::time::Duration>,
}

#[derive(Debug, serde::Deserialize)]
pub struct Wire {
    pub period_ms: Millis<u16>,
}

pub fn elapsed_ms() -> Millis<u64> {
    Millis(0)
}
