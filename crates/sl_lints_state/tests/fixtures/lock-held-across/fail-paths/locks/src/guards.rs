//! The lock helper
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The guard
pub fn held(mutex: &Mutex<u8>) -> MutexGuard<'_, u8> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
