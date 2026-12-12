//! Numbers whose unit only a doc comment gives.

pub struct Documented {
    /// How long a page write may take, in ms.
    pub write: u32,
    /// Buffer size, bytes.
    pub buffer: u32,
    /// Time since boot (ms).
    pub boot: u64,
    /// Seconds since boot
    pub up: u32,
}
