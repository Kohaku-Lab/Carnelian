//! Entry point for `logpulse`.

include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));

fn main() {
    carnelian_tracebacks::install();
    logpulse::main();
}
