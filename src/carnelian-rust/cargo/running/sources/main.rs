//! The program around a module that has a `main`.

#[allow(dead_code)]
mod program;
#[allow(dead_code)]
mod traceback {
{TRACEBACK}
}

/// Carnelian line-origin map for `program.rs`.
const MAP: &str = include_str!("program.tb");

/// Runs it. When it stops, it says why, and nothing about Rust.
fn main() {
    std::panic::set_hook(Box::new(|why| {
        traceback::print_panic(why, MAP);
        #[cfg(target_os = "wasi")]
        std::process::exit(101);
    }));

    {CALL}
}
