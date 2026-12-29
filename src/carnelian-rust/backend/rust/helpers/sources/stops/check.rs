//! An assertion that compares two values.

/// Check a pair and show both values if the comparison fails.
#[track_caller]
pub fn check<A: Repr + ?Sized, B: Repr + ?Sized>(
    left: &A,
    right: &B,
    holds: impl FnOnce(&A, &B) -> bool,
    line: &str,
) {
    assert!(holds(left, right), "{line}\n  left = {}, right = {}", repr(left), repr(right));
}
