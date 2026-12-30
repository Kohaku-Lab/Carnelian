//! Fixed-size byte arrays passed to a crate.

/// The bytes as a fixed array, or a length error at the call site.
pub fn byte_array<const N: usize>(bytes: &[u8], line: u32) -> &[u8; N] {
    match bytes.try_into() {
        Ok(array) => array,
        Err(_) => panic!("{FILE}:{line}: expected {N} bytes, got {}", bytes.len()),
    }
}
