//! A `RefCell` borrow is no lock, a thread-local's `with` is no lock helper.
use std::cell::RefCell;
use std::sync::{Mutex, MutexGuard};

thread_local! {
    static FORKING: RefCell<Option<u8>> = const { RefCell::new(None) };
}

pub struct State {
    held: Mutex<u8>,
}

impl State {
    /// A lock helper named as `LocalKey::with`
    pub fn with<T>(&self, f: impl FnOnce(&mut u8) -> T) -> T {
        let mut held = self.held.lock().expect("nothing panics while it is held");
        f(&mut held)
    }
}

/// The lock's guard stays alive while this thread's cell is borrowed
pub fn prepare(table: &Mutex<u8>) {
    let locked = table.lock().unwrap();
    FORKING.with(|f| {
        if let Ok(mut f) = f.try_borrow_mut() {
            *f = Some(*locked);
        }
    });
}

/// A lock taken while a cell is borrowed
pub fn borrowed_first(cell: &RefCell<u8>, table: &Mutex<u8>) {
    let mut c = cell.borrow_mut();
    let locked: MutexGuard<'_, u8> = table.lock().unwrap();
    *c = *locked;
}
