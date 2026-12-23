//! The crate's lock helper, named like the function of `marks`
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The guard
pub(crate) fn held(mutex: &Mutex<u8>) -> MutexGuard<'_, u8> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
