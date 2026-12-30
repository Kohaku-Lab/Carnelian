//! Loops over what changes.

/// What comes next, or a stop because something came or went in a loop.
pub fn unchanged<T>(next: Result<T, carnelian_std::Changed>, line: u32) -> T {
    match next {
        Ok(next) => next,
        Err(_) => panic!("{FILE}:{line}: this changed its size while a loop goes through it"),
    }
}
