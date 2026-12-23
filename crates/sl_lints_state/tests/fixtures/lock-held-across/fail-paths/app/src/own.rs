//! A private helper, called from its own module and one inside it
use std::sync::{Mutex, MutexGuard, PoisonError};

fn mine(mutex: &Mutex<u8>) -> MutexGuard<'_, u8> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Held across the write
pub fn here(m: &Mutex<u8>) -> std::io::Result<()> {
    let v = mine(m);
    std::fs::write("state", [*v])
}

pub mod inner {
    //! One level down
    use std::sync::Mutex;

    /// Held across the write
    pub fn below(m: &Mutex<u8>) -> std::io::Result<()> {
        let v = super::mine(m);
        std::fs::write("state", [*v])
    }
}
