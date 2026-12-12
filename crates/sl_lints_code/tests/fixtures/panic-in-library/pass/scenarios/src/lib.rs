//! Scenarios that drive fx: a crate of a test layer, test code as a whole, so its panics are not reported.
pub fn run(x: Option<u8>) -> u8 {
    let a = fx::f(x).unwrap();
    let b = "7".parse::<u8>().unwrap();
    assert!(a < b);
    if a == 0 {
        panic!("a scenario fails by panicking");
    }
    a + b
}
