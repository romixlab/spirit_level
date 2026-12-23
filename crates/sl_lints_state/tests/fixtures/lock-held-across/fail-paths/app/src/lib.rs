//! x
mod globbed;
mod own;
use locks::guards as g;
use std::sync::Mutex;

/// The helper by its full path
pub fn full(m: &Mutex<u8>) -> std::io::Result<()> {
    let v = locks::guards::held(m);
    std::fs::write("state", [*v])
}

/// The helper through its module's other name
pub fn renamed(m: &Mutex<u8>) -> std::io::Result<()> {
    let v = g::held(m);
    std::fs::write("state", [*v])
}

/// The helper through its crate's root
pub fn exported(m: &Mutex<u8>) -> std::io::Result<()> {
    let v = locks::held(m);
    std::fs::write("state", [*v])
}

/// The helper through a module that exports everything of it
pub fn through_prelude(m: &Mutex<u8>) -> std::io::Result<()> {
    let v = locks::prelude::held(m);
    std::fs::write("state", [*v])
}
