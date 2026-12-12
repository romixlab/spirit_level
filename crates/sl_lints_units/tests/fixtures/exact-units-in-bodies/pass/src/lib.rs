//! Typed values and plain numbers that are no quantity.

pub struct Millis<T>(pub T);

pub const RETRIES_PER_PAGE: u32 = 4;

pub fn set_timeout(timeout: Millis<u32>) -> u32 {
    timeout.0
}

pub fn run(t: Millis<u32>, items: u32, cell: &std::cell::Cell<u32>) -> u32 {
    let count = 5;
    let scaled = items * 1000;
    let delay_ms: Millis<u32> = Millis(500);
    if t.0 == 0 || delay_ms.0 == 0 {
        return 0;
    }
    set_timeout(t) + count + scaled + delay_ms.0 + cell.get() * 2
}

pub struct Config {
    pub timeout: Millis<u32>,
}

/// Locals whose value the syntax cannot show to be a plain number, and `.get()` in a crate without `exact_units`
pub fn unknown(cfg: &Config, cell: &std::cell::Cell<u32>) -> u32 {
    let timeout_ms = &cfg.timeout;
    let lease_s = cell.get();
    let delay_ms = Millis(lease_s * 2);
    let typed = |period: Millis<u32>, untyped_ms| period.0 + untyped_ms;
    typed(Millis(timeout_ms.0), 1) + delay_ms.0
}

/// Rounding to places converts nothing, and `0.0` is the ignored `0`
pub fn rounded(level_db: f64) -> f64 {
    if level_db == 0.0 {
        return 0.0;
    }
    (level_db * 1e3).round() / 1e3 + f64::floor(level_db * 100.0) / 100.0
}
