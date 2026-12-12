//! A thread-local in the block of a fork handler's that no handler reaches is still hidden state.
use std::cell::{Cell, RefCell};
thread_local! {
    /// Set by [prepare]
    static FORKING: RefCell<Option<u8>> = const { RefCell::new(None) };
    pub static DEPTH: Cell<u8> = const { Cell::new(0) };
}
pub fn install() -> i32 {
    unsafe { libc::pthread_atfork(Some(prepare), None, None) }
}
extern "C" fn prepare() {
    FORKING.with(|f| *f.borrow_mut() = Some(1));
}
