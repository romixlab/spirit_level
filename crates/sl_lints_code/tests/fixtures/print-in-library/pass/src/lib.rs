//! x
pub fn f() -> String { format!("hi") }
#[cfg(test)]
mod tests { #[test] fn t() { println!("ok"); } }
/// Called by build scripts: the lines are cargo's protocol, not output
pub fn emit(k: &str, v: &str, path: &str, line: &str) {
    println!("cargo:rustc-env={k}={v}");
    println!("cargo:rerun-if-changed={}", path);
    println!("cargo::rustc-check-cfg=cfg(x)");
    println!(r"cargo::{line}");
    print!("cargo::metadata={k}\n");
}
