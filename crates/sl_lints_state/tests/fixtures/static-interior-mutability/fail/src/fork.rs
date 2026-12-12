//! A static beside fork handlers that no handler reaches is still shared state.
use std::sync::Mutex;
static HANDLED: Mutex<u8> = Mutex::new(0);
static ELSEWHERE: Mutex<u8> = Mutex::new(0);
pub fn install() -> i32 {
    unsafe { libc::pthread_atfork(Some(prepare), None, None) }
}
extern "C" fn prepare() {
    let _g = HANDLED.lock();
}
pub fn count() {
    let _g = ELSEWHERE.lock();
}
