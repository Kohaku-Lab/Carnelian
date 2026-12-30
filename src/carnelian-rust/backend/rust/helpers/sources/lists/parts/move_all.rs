//! All items of a list, moved to another one.

/// Moves all items into a list that is empty. If somebody put something there, this stops and names the line.
pub fn move_all<T>(from: &mut Vec<T>, to: &mut Vec<T>, line: u32) {
    if !to.is_empty() {
        panic!("{FILE}:{line}: the list changed while it was being sorted");
    }
    std::mem::swap(from, to);
}
