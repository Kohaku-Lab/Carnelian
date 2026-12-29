//! Checks the SHA-1 binding for each result the detector can report.

use super::fixed::accepted_sha1;
use sha1_checked::CollisionResult;

/// Only an unflagged digest reaches the caller.
#[test]
fn checked_sha1_rejects_both_kinds_of_warning() {
    let hash = [42; 20].into();
    assert_eq!(accepted_sha1(&CollisionResult::Ok(hash)), Some(vec![42; 20]));
    assert_eq!(accepted_sha1(&CollisionResult::Collision(hash)), None);
    assert_eq!(accepted_sha1(&CollisionResult::Mitigated(hash)), None);
}
