//! Turns `matcher.crn` into Rust before the crate is compiled.

/// Compile the Carnelian modules beside the Rust files.
fn main() {
    carnelian::build("src");
}
