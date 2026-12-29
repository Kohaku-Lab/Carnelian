//! Looking for a key.

use std::hash::{BuildHasher, Hash};

use hashbrown::Equivalent;

use crate::dict::Dict;

impl<K, V, S: BuildHasher> Dict<K, V, S> {
    /// The value for a key.
    pub fn get<Q>(&self, key: &Q) -> Option<&V>
    where
        Q: ?Sized + Hash + Equivalent<K>,
    {
        let at = self.place(key).1?;
        self.slots[at].as_ref().map(|slot| &slot.value)
    }

    /// The value for a key, to change it.
    pub fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut V>
    where
        Q: ?Sized + Hash + Equivalent<K>,
    {
        let at = self.place(key).1?;
        self.slots[at].as_mut().map(|slot| &mut slot.value)
    }

    /// The key that is there, and its value.
    pub fn get_key_value<Q>(&self, key: &Q) -> Option<(&K, &V)>
    where
        Q: ?Sized + Hash + Equivalent<K>,
    {
        let at = self.place(key).1?;
        self.slots[at].as_ref().map(|slot| (&slot.key, &slot.value))
    }

    /// Whether there is an entry for a key.
    pub fn contains_key<Q>(&self, key: &Q) -> bool
    where
        Q: ?Sized + Hash + Equivalent<K>,
    {
        self.place(key).1.is_some()
    }
}
