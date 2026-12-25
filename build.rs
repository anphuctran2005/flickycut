//! Tells the linker where tools\build.ps1 puts the import libraries of the DLLs.
fn main() {
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo::rustc-link-search=native={root}/out/obj");
    println!("cargo::rerun-if-changed=build.rs");
}
