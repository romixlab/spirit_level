//! Scenarios: a crate of a test layer, its public helpers are not checked.
pub fn scenario() {
    let _ = fx_a::used();
}

pub fn helper_nobody_calls() {}
