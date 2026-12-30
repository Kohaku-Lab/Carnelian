fn main() {
    println!("cargo::rustc-check-cfg=cfg(steps)");
    if std::env::var_os("CARNELIAN_STEPS").is_some() {
        println!("cargo::rustc-cfg=steps");
    }
    println!("cargo::rerun-if-env-changed=CARNELIAN_FORM");
    println!("cargo::rerun-if-env-changed=CARNELIAN_PLAIN");
    carnelian::build("src");
}
