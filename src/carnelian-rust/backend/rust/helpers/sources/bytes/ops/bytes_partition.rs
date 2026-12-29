//! Partitioning bytes around the first occurrence of a separator.

/// Splits `data` into `(before, sep, after)` around the first `sep`.
pub fn bytes_partition(data: &[u8], sep: &[u8], line: u32) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    if sep.is_empty() {
        panic!("{FILE}:{line}: empty separator");
    }

    let found = if sep.len() <= data.len() {
        data.windows(sep.len()).position(|one| one == sep)
    } else {
        None
    };

    match found {
        Some(at) => (data[..at].to_vec(), sep.to_vec(), data[at + sep.len()..].to_vec()),
        None => (data.to_vec(), Vec::new(), Vec::new()),
    }
}
