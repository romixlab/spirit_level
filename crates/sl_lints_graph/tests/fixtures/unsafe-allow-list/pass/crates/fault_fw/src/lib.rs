//! A crate of a test layer with unsafe code: the map marks it unsafe, and the lint sees the code.
pub fn fault() -> u8 { unsafe { *core::ptr::null::<u8>() } }
