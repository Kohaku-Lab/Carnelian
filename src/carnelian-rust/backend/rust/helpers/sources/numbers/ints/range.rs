//! Counting with steps.

/// The ints from `from` up to `to`, or down to it, or a stop that names the line when the steps
/// are 0.
pub fn range(from: i64, to: i64, step: i64, line: u32) -> impl Iterator<Item = i64> {
    if step == 0 {
        panic!("{FILE}:{line}: with steps of 0 this never ends");
    }

    let all = std::iter::successors(Some(from), move |at| at.checked_add(step));
    all.take_while(move |at| if step > 0 { *at < to } else { *at > to })
}
