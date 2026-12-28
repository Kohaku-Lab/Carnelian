//! Items that get a place in a list.

/// Puts an item before the one at `at`, counted from the end when it is negative.
pub fn insert<T>(all: &mut Vec<T>, at: i64, item: T) {
    let len = all.len() as i64;
    let at = if at < 0 { at + len } else { at };
    all.insert(at.clamp(0, len) as usize, item);
}
