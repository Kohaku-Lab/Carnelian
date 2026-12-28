//! Ints of another size.

/// The number as an int of the size that is needed, if it is one of them.
pub fn fit<T: TryFrom<i64>>(number: i64, line: u32) -> T {
    match T::try_from(number) {
        Ok(number) => number,
        Err(_) => panic!("{FILE}:{line}: {number} does not fit here"),
    }
}
