//! Looking up an object that is only lent.

/// An object that is only lent, as a key.
pub struct SeenKey<'a, T> {
    seen: Seen<'a, T>,
    hashed: fn(&dyn carnelian_std::own::At<T>) -> i64,
}

impl<'a, T> SeenKey<'a, T> {
    /// The object with what a key needs.
    pub fn new(
        one: &'a dyn carnelian_std::own::At<T>,
        equals: fn(&dyn carnelian_std::own::At<T>, &dyn carnelian_std::own::At<T>) -> bool,
        hashed: fn(&dyn carnelian_std::own::At<T>) -> i64,
    ) -> Self {
        Self { seen: Seen::new(one, equals), hashed }
    }
}

impl<T> std::hash::Hash for SeenKey<'_, T> {
    /// The same as for the object itself.
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_i64((self.hashed)(self.seen.one));
    }
}

impl<T, K: carnelian_std::own::At<T>> carnelian_std::Equivalent<K> for SeenKey<'_, T> {
    /// Whether a key is this object, or equal to it.
    fn equivalent(&self, key: &K) -> bool {
        self.seen.is(key)
    }
}

impl<T: std::fmt::Debug> std::fmt::Debug for SeenKey<'_, T> {
    /// What the object holds.
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&*self.seen.one.borrow(), out)
    }
}
