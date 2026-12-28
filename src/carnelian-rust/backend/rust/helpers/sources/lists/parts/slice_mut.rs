//! Stretches of a list whose items change.

/// The items from `from` up to `to`, each counted from the end when it is negative.
pub fn slice_mut<T>(all: &mut [T], from: i64, to: i64) -> &mut [T] {
    let len = all.len() as i64;
    let place = |at: i64| {
        let at = if at < 0 { at + len } else { at };
        at.clamp(0, len) as usize
    };

    let (from, to) = (place(from), place(to));
    &mut all[from..to.max(from)]
}
