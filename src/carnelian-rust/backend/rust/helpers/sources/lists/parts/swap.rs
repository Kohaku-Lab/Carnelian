//! Items that change places.

/// Lets two items change places, each counted from the end when its number is negative, or stops and
/// names the line.
pub fn swap<T>(all: &mut [T], first: i64, second: i64, line: u32) {
    let len = all.len();
    let place = |at: i64| {
        let place = if at < 0 { at + len as i64 } else { at };
        match usize::try_from(place).ok().filter(|place| *place < len) {
            Some(place) => place,
            None => panic!("{FILE}:{line}: there is no item {at} in a list of {len}"),
        }
    };
    all.swap(place(first), place(second));
}
