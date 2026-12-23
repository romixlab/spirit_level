//! x
mod locks;
mod marks;
use marks::{Mark, held as span_of};
use std::sync::Mutex;

/// `marks::held` returns a span; the private `held` of the crate `mock` cannot be meant
pub fn another_crate(m: &Mark) -> std::io::Result<()> {
    let span = marks::held(m);
    std::fs::write("span", [span])
}

/// The same function under another name, and through the crate's root
pub fn renamed(m: &Mark) -> std::io::Result<()> {
    let span = span_of(m);
    std::fs::write("span", [span])?;
    let span = crate::marks::held(m);
    std::fs::write("span", [span])
}

/// `Mark::marked` is this crate's; the private method of the crate `mock` cannot be meant
pub fn method(m: &Mark) -> std::io::Result<()> {
    let span = m.marked();
    std::fs::write("span", [span])
}

/// The value, copied out of the guard
pub fn value(m: &Mutex<u8>) -> u8 {
    *locks::held(m)
}
