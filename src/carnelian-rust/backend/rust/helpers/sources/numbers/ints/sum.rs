//! Ints that are added up.

/// The sum of ints, or a stop that names the line when it does not fit.
pub fn sum(all: &[i64], line: u32) -> i64 {
    let sum: i128 = all.iter().map(|one| i128::from(*one)).sum();
    match i64::try_from(sum) {
        Ok(sum) => sum,
        Err(_) => panic!("{FILE}:{line}: the result does not fit into int"),
    }
}
