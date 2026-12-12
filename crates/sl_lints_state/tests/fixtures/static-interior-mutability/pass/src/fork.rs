//! A fork handler takes no argument: its state is a static or a thread-local.
use std::cell::RefCell;
use std::sync::{Mutex, MutexGuard};

static LOCKED: Mutex<Vec<i32>> = Mutex::new(Vec::new());

thread_local! {
    static FORKING: RefCell<Option<MutexGuard<'static, Vec<i32>>>> = const { RefCell::new(None) };
}

fn locked() -> MutexGuard<'static, Vec<i32>> {
    LOCKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn install() -> i32 {
    // SAFETY: the handlers never unwind
    unsafe { libc::pthread_atfork(Some(prepare), Some(parent), None) }
}

extern "C" fn prepare() {
    let g = locked();
    FORKING.with(|f| *f.borrow_mut() = Some(g));
}

extern "C" fn parent() {
    FORKING.with(|f| f.borrow_mut().take());
}
