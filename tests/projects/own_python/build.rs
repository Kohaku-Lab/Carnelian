//! Compiles the Carnelian files.

/// Runs before the crate is built.
fn main() {
    carnelian::build("src");
}
