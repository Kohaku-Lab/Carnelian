//! The hash of an enum that can be a key.

/// The same number for values that are equal.
fn __hash__(&self) -> {RETURN} {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash({VALUE}, &mut hasher);
    {RESULT}
}
