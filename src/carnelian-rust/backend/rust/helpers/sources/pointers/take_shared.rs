//! Things that somebody gets for good.

/// Gives a thing itself, and stops where another name still has it.
pub fn take_shared<T>(value: Shared<T>, line: u32) -> T {
    match alone(value) {
        Some(inside) => inside,
        None => panic!("{FILE}:{line}: this is given away, and something else still has it"),
    }
}
