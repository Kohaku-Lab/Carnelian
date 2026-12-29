//! The program around a module that has a `main`.

#[allow(dead_code)]
mod program;

/// Runs it. When it stops, it says why, and nothing about Rust.
fn main() {
    std::panic::set_hook(Box::new(|why| {
        let text = why.payload().downcast_ref::<String>().cloned();
        let text = text.or_else(|| why.payload().downcast_ref::<&str>().map(|one| one.to_string()));
        eprintln!("{}", text.unwrap_or_else(|| why.to_string()));
    }));

    {CALL}
}
