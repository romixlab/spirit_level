//! Quantities inside function bodies.

pub const MV_PER_LSB: u32 = 805;

pub fn set_timeout(timeout_ms: u32) -> u32 {
    timeout_ms
}

pub fn run(elapsed_ms: u32) -> u32 {
    let delay_ms = 500;
    let elapsed_us = elapsed_ms * 1000;
    set_timeout(250) + delay_ms + elapsed_us
}

pub fn read(vbat_mv: u32, temp_c: i16) -> f32 {
    let short = vbat_mv as u16;
    if temp_c > 85 {
        return 0.0;
    }
    let volts = vbat_mv as f32 * 0.001;
    volts + f32::from(short)
}

pub fn tripled(t: exact_units::Millis) -> u32 {
    t.get() * 3
}

pub fn measured(start: std::time::Instant, buf: &[u8], text: &str) -> Option<u64> {
    let elapsed_ms = start.elapsed().as_millis();
    let size_bytes = buf.len();
    let limit_ms = text.parse::<u64>().ok()?;
    let wait_s = u64::from_le_bytes([0; 8]);
    let total_us = (elapsed_ms as u64).saturating_mul(3);
    let rounded = (size_bytes as f64 * 0.5).round();
    let scaled_ms = if rounded > 1.0 { limit_ms + 1 } else { wait_s };
    let double = |period_ms: u32| period_ms * 2;
    Some(total_us + scaled_ms + u64::from(double(3)))
}

pub fn conversions(wait_s: f64, rate_hz: f64) -> f64 {
    wait_s * 1e3 + rate_hz * 1e-6
}

pub fn taken(t: exact_units::Millis) -> u32 {
    let lease_ms = t.get();
    lease_ms
}
