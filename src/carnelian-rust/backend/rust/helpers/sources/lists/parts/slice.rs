//! Stretches of a list.

/// The items from `from` up to `to`, each counted from the end when it is negative.
pub fn slice<T>(all: &[T], from: i64, to: i64) -> &[T] {
    let len = all.len() as i64;
    let place = |at: i64| {
        let at = if at < 0 { at + len } else { at };
        at.clamp(0, len) as usize
    };

    all.get(place(from)..place(to)).unwrap_or(&[])
}
