//! Numbers by which a dict finds several values that belong together.

/// The number that a tuple begins with.
const FIRST: u64 = 2870177450012600261;
/// The numbers by which each part is mixed in.
const BY: [u64; 2] = [11400714785074694791, 14029467366897019727];

/// The number of a tuple, made of those of its parts in the way of Python.
pub fn hash_all(parts: &[i64]) -> i64 {
    let mut all = FIRST;
    for part in parts {
        all = all.wrapping_add((*part as u64).wrapping_mul(BY[1]));
        all = all.rotate_left(31).wrapping_mul(BY[0]);
    }

    match all.wrapping_add(parts.len() as u64 ^ (FIRST ^ 3527539)) {
        u64::MAX => 1546275796,
        all => all as i64,
    }
}
