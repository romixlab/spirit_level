//! x
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The state
pub struct State(pub Mutex<u8>);

impl State {
    /// The guard, for this crate's own methods
    fn marked(&self) -> MutexGuard<'_, u8> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The value
    pub fn value(&self) -> u8 {
        *self.marked()
    }
}

/// The value behind a lock
pub fn read_out(mutex: &Mutex<u8>) -> u8 {
    *held(mutex)
}

/// The guard, for this file only
fn held(mutex: &Mutex<u8>) -> MutexGuard<'_, u8> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
