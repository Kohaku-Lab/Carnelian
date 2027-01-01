//! Compiles the Carnelian files.

/// Runs before the crate is built.
fn main() {
    carnelian::build("src");

    // On macOS, Python is found when the module is loaded. `maturin` says the same.
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|name| name == "macos") {
        println!("cargo:rustc-cdylib-link-arg=-undefined");
        println!("cargo:rustc-cdylib-link-arg=dynamic_lookup");
    }
}
