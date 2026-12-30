fn main() {
    println!("cargo::rustc-check-cfg=cfg(steps)");
    if std::env::var_os("CARNELIAN_STEPS").is_some() {
        println!("cargo::rustc-cfg=steps");
    }
    carnelian::build("src");
}
