//! Rust calls that signal failure without a message.

/// The value, or a stop that names the call and its source line.
pub fn stop_unit<T>(result: Result<T, ()>, name: &str, line: u32) -> T {
    match result {
        Ok(value) => value,
        Err(()) => panic!("{FILE}:{line}: {name} failed"),
    }
}
