//! The number of one byte.

/// Gives the numeric value of a single byte.
pub fn ord_byte(data: &[u8], line: u32) -> i64 {
    match data {
        [byte] => i64::from(*byte),
        _ => panic!("{FILE}:{line}: ord needs exactly one byte"),
    }
}
