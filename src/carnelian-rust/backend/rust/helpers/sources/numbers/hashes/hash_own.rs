//! Numbers that a class says itself.

/// The number of an object, from what it says. Python has no -1 there.
pub fn hash_own(number: i64) -> i64 {
    match number {
        -1 => -2,
        number => number,
    }
}
