//! Items that are taken out of a list.

/// Takes out an item, counted from the end when `at` is negative, or stops and names the line.
pub fn pop<T>(all: &mut Vec<T>, at: i64, line: u32) -> T {
    let len = all.len() as i64;
    let place = if at < 0 { at + len } else { at };
    if !(0..len).contains(&place) {
        panic!("{FILE}:{line}: there is no item {at} in a list of {len}");
    }
    all.remove(place as usize)
}
