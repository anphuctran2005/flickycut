//! Tells the linker where tools\build.ps1 puts the import libraries and icon resource.
fn main() {
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo::rustc-link-search=native={root}/out/obj");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=assets/flickycut.ico");
    println!("cargo::rerun-if-changed=assets/flickycut.rc");
    let res = format!("{root}/out/obj/flickycut.res");
    if std::path::Path::new(&res).exists() {
        println!("cargo::rustc-link-arg-bin=flickycut={res}");
    }
}
