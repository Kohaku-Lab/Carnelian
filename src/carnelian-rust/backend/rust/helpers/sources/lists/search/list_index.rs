//! Searching for an item in a list.

/// The index of the first occurrence of `item` in `all[start:end]`, or a stop naming the line.
pub fn list_index<T: PartialEq<U>, U: ?Sized>(
    all: &[T],
    item: &U,
    start: i64,
    end: i64,
    line: u32,
) -> i64 {
    let count = all.len() as i64;
    let end = if end > count { count } else if end < 0 { (end + count).max(0) } else { end };
    let start = if start < 0 { (start + count).max(0) } else { start };

    if start <= end {
        let found = all[start as usize..end as usize].iter().position(|one| one == item);
        if let Some(offset) = found {
            return start + offset as i64;
        }
    }
    panic!("{FILE}:{line}: item is not in list");
}
