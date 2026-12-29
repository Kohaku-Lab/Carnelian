//! Counts of Rust.

/// The count as an int, or a stop that names the line when it does not fit into one.
pub fn count<T: TryInto<i64> + Copy + std::fmt::Display>(count: T, line: u32) -> i64 {
    match count.try_into() {
        Ok(number) => number,
        Err(_) => panic!("{FILE}:{line}: {count} does not fit into int"),
    }
}
