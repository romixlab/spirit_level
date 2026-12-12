//! The bodies of fuzz targets: a panic is the finding a fuzz target reports.
pub fn parse(data: &[u8]) {
    let n = std::str::from_utf8(data).unwrap().len();
    if n > 3 {
        check(n);
    }
}
fn check(n: usize) {
    if n == 7 {
        panic!("seven bytes decoded differently");
    }
}
