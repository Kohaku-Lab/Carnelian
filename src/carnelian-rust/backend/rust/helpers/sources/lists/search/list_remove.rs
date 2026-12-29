//! Removing the first matching item from a list.

/// Removes the first occurrence of `item` from `all`, or stops naming the line.
pub fn list_remove<T: PartialEq<U>, U: ?Sized>(all: &mut Vec<T>, item: &U, line: u32) {
    match all.iter().position(|one| one == item) {
        Some(at) => {
            all.remove(at);
        }
        None => panic!("{FILE}:{line}: item is not in list"),
    }
}
