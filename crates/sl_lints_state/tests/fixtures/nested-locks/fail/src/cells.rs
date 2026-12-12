//! A lock taken inside a thread-local's `with` is a second lock, as is a helper named `with` on a type.
use std::cell::RefCell;
use std::sync::Mutex;

thread_local! {
    static SEEN: RefCell<u8> = const { RefCell::new(0) };
}

pub struct State {
    held: Mutex<u8>,
}

impl State {
    pub fn with<T>(&self, f: impl FnOnce(&mut u8) -> T) -> T {
        let mut held = self.held.lock().expect("nothing panics while it is held");
        f(&mut held)
    }
}

pub fn inside(a: &Mutex<u8>, b: &Mutex<u8>) {
    let ga = a.lock().unwrap();
    SEEN.with(|s| *s.borrow_mut() = *ga + *b.lock().unwrap());
}

pub fn helper(a: &Mutex<u8>, state: &State) {
    let ga = a.lock().unwrap();
    state.with(|s| *s = *ga);
}
