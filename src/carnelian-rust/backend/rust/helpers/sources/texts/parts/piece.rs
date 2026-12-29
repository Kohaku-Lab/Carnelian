//! One of several pieces.

/// A piece, counted from the end when `at` is negative, or a stop that names the line.
pub fn piece<'a>(all: &[&'a str], at: i64, line: u32) -> &'a str {
    let place = if at < 0 { at + all.len() as i64 } else { at };
    match usize::try_from(place).ok().and_then(|place| all.get(place)) {
        Some(piece) => piece,
        None => panic!("{FILE}:{line}: there is no item {at} in a list of {}", all.len()),
    }
}
