//! Counting occurrences of an item in a list.

/// How many times `item` appears in `all`.
pub fn list_count<T: PartialEq<U>, U: ?Sized>(all: &[T], item: &U) -> i64 {
    all.iter().filter(|one| *one == item).count() as i64
}
