//! Where the first of several values stands.

/// The number of the first value that no other comes before, or a stop that names the line when there is none.
pub fn first_at<T>(
    all: &[T],
    line: u32,
    order: impl Fn(&T, &T) -> std::cmp::Ordering,
) -> i64 {
    let mut best = 0;
    for at in 1..all.len() {
        if order(&all[at], &all[best]).is_lt() {
            best = at;
        }
    }
    if all.is_empty() {
        panic!("{FILE}:{line}: the list is empty");
    }
    best as i64
}
