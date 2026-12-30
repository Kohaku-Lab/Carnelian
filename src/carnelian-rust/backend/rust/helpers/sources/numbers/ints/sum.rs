//! Ints that are added up.

/// The sum of ints, or a stop that names the line when it does not fit.
pub fn sum(all: impl IntoIterator<Item = impl std::borrow::Borrow<i64>>, line: u32) -> i64 {
    let sum: i128 = all.into_iter().map(|one| i128::from(*one.borrow())).sum();
    match i64::try_from(sum) {
        Ok(sum) => sum,
        Err(_) => panic!("{FILE}:{line}: the result does not fit into int"),
    }
}
