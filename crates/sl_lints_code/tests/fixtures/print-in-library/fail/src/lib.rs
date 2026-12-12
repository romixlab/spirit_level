//! x
pub fn f(x: u8) { println!("{x}"); dbg!(x); }
pub fn g() {
    println!("cargo: not found");
    eprintln!("cargo:warning=stderr is not read by cargo");
    println!("run cargo:rustc-env=A=B");
}
