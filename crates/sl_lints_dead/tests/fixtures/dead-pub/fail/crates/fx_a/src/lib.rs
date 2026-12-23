//! A library with public items nobody else names.
mod inner;

pub use inner::Reexported;

pub struct Ret;

pub fn used() -> Ret {
    Ret
}

pub fn dead() {}

pub mod open {
    pub fn also_dead() {}
}

pub(crate) fn private() {}

pub fn used_in_test_only() {
    private();
}

pub fn used_by_scenarios_only() {}

pub fn used_in_tests_of_another() {}

#[cfg(test)]
mod tests {
    #[test]
    fn t() {
        super::used_in_unit_tests();
    }
}

pub fn used_in_unit_tests() {}
