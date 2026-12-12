//! Fixture.

/// How long to wait
pub const READ_TIMEOUT: u64 = 500;

/// Settings
pub struct Settings {
    /// Between polls
    pub poll_interval: u32,
    /// Largest frame
    pub max_frame_size: usize,
    /// How long the seals take: a plural before the quantity is no count
    pub seals_latency: u32,
    /// A class of latency counts nothing
    pub latency_class: u8,
}
