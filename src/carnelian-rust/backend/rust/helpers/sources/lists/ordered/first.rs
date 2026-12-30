//! The first of several values.

/// The first value that no other comes before, or a stop that names the line when there is none.
pub fn first<T: Copy>(all: impl IntoIterator<Item = T>, line: u32, order: impl Fn(T, T) -> std::cmp::Ordering) -> T {
    let best = all.into_iter().reduce(|best, one| if order(one, best).is_lt() { one } else { best });
    match best {
        Some(best) => best,
        None => panic!("{FILE}:{line}: the list is empty"),
    }
}
