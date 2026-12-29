//! A synchronous Rust entry point for an asynchronous Carnelian program.

include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));

/// Reads each shop's inventory.
fn main() {
    carnelian_tracebacks::install();
    fetched::main();
}
