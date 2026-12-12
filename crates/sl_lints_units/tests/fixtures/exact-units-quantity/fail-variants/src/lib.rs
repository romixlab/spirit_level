//! Enum variants that hold one number are named for it.

pub enum Event {
    Timeout(u32),
    ReadDelayMs(u16),
    Expires(u64),
    Retries(u8),
    Pair(u32, u32),
    Count(u32),
}
