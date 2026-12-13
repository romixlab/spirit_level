//! Every lint of the units analysis against its pass and fail projects; and the types the pointer-sized fixtures
//! expect compile against `exact_units`, which the fixtures do not depend on.

use exact_units::prefix::{Milli, Nano, One};
use exact_units::units::{Byte, Second};
use exact_units::{Fixed, Index, Range, RangeU64, Seq};

#[test]
fn fixtures() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    sl_testkit::check(&sl_lints_units::UNITS, &dir);
}

macro_rules! suggested {
    ($($name:ident = $ty:ty;)*) => {
        $(#[expect(dead_code, reason = "declared so the compiler checks the type")] type $name = $ty;)*

        const SUGGESTED: &[&str] = &[$(stringify!($ty)),*];
    };
}

suggested! {
    Length = Fixed<Byte, One, u64>;
    Skew = Fixed<Second, Milli, i64>;
    Elapsed = Fixed<Second, Nano, u64>;
    NonZeroLength = Fixed<Byte, One, u64, RangeU64<1, 18446744073709551615>>;
    Header = Fixed<Byte, One, u8, Range<0, 64>>;
}

/// `Index` and `Seq` take the unsigned storages the plain-number lint offers.
#[expect(dead_code, reason = "declared so the compiler checks the types")]
struct Positions {
    slot: Index<Byte, u64>,
    packet: Seq<Byte, u64>,
}

#[test]
fn fixtures_expect_types_that_compile() {
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let expected: String = ["exact-units-quantity", "exact-units-in-bodies"]
        .iter()
        .map(|lint| {
            let path = fixtures.join(lint).join("fail-pointer-sized/expect.toml");
            std::fs::read_to_string(path).expect("the fixture's expectations")
        })
        .collect();
    let expected = expected.replace(' ', "");
    for ty in SUGGESTED {
        let ty = ty.replace(' ', "");
        assert!(expected.contains(&ty), "no fixture expects `{ty}`");
    }
}
