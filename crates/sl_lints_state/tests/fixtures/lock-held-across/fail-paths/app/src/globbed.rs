//! The helper brought in with everything else
use locks::prelude::*;
use std::sync::Mutex;

/// Held across the write
pub fn globbed(m: &Mutex<u8>) -> std::io::Result<()> {
    let v = held(m);
    std::fs::write("state", [*v])
}
