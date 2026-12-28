//! Counts of Rust.

/// The count as an int, or a stop that names the line when it does not fit into one.
pub fn count(count: usize, line: u32) -> i64 {
    match i64::try_from(count) {
        Ok(number) => number,
        Err(_) => panic!("{FILE}:{line}: {count} does not fit into int"),
    }
}
