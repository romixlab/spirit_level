//! Test code: a `#[cfg(test)]` module in a file of its own, so its error enum is not checked.

pub enum FixtureError {
    A,
    B,
    C,
    D,
    E,
}
