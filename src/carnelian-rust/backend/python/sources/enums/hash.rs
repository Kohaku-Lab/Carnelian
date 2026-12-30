//! The hash of an enum that can be a key.

/// The same number for values that are equal.
fn __hash__(&self) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&self.value, &mut hasher);
    std::hash::Hasher::finish(&hasher)
}
