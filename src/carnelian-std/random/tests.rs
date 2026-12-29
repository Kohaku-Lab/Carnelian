//! The bounds of a request for random bytes.

use super::os_random;

/// Requests from zero to more than a page return exactly as many bytes as asked for.
#[test]
fn counts() {
    for count in [0, 1, 4097] {
        assert_eq!(os_random(count).unwrap().len(), count as usize);
    }
}

/// A mistake of the caller stops the program.
#[test]
#[should_panic(expected = "a count is never negative")]
fn negative() {
    let _ = os_random(-1);
}
