//! Items of a list that change.

/// An item to change, counted from the end when `at` is negative, or a stop that names the line.
pub fn item_mut<T>(all: &mut [T], at: i64, line: u32) -> &mut T {
    let len = all.len();
    let place = if at < 0 { at + len as i64 } else { at };
    match usize::try_from(place).ok().and_then(|place| all.get_mut(place)) {
        Some(item) => item,
        None => panic!("{FILE}:{line}: there is no item {at} in a list of {len}"),
    }
}
