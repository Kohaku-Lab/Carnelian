//! Bytes of ints.

/// A byte for each int, or a stop that names the line when one does not fit.
pub fn to_bytes(numbers: &[i64], line: u32) -> Vec<u8> {
    let byte = |number: &i64| match u8::try_from(*number) {
        Ok(byte) => byte,
        Err(_) => panic!("{FILE}:{line}: {number} is no byte"),
    };
    numbers.iter().map(byte).collect()
}
