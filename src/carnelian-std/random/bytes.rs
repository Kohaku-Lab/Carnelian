//! Requests for bytes from the system's secure random source.

use std::io;

/// Returns `count` random bytes or the system error. A negative count stops the program.
#[track_caller]
pub fn os_random(count: i64) -> io::Result<Vec<u8>> {
    assert!(count >= 0, "a count is never negative");
    let count = usize::try_from(count).expect("too many bytes");
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(count).map_err(io::Error::other)?;
    bytes.resize(count, 0);

    getrandom::fill(&mut bytes).map_err(io::Error::other)?;
    Ok(bytes)
}
