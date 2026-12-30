//! Floats that are added up.

/// The sum of floats, with what each step loses added at the end.
pub fn sum_floats(all: impl IntoIterator<Item = impl std::borrow::Borrow<f64>>) -> f64 {
    let (mut sum, mut lost) = (0.0_f64, 0.0_f64);

    for one in all {
        let one = *one.borrow();
        let next = sum + one;
        lost += if sum.abs() >= one.abs() { (sum - next) + one } else { (one - next) + sum };
        sum = next;
    }
    if lost.is_finite() { sum + lost } else { sum }
}
