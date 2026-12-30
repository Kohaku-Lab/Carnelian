fn main() {
    println!("cargo::rerun-if-env-changed=CARNELIAN_PLAIN");
    carnelian::build("src");
}
