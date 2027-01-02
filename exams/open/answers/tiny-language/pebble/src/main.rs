//! Entry point for `pebble`.

include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));

fn main() {
    carnelian_tracebacks::install();
    pebble::main();
}
