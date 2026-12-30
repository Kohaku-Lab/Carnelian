//! Putting entries in, and taking them out.

use std::hash::{BuildHasher, Hash};

use hashbrown::Equivalent;

use crate::dict::slots::{hash_at, Slot};
use crate::dict::Dict;

impl<K: Hash + Eq, V, S: BuildHasher> Dict<K, V, S> {
    /// Puts in a value for a key, and gives the one that was there. A key that is there keeps its place.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        let (hash, place) = self.place(&key);
        if let Some(slot) = place.and_then(|at| self.slots[at].as_mut()) {
            return Some(std::mem::replace(&mut slot.value, value));
        }

        self.push(hash, key, value);
        None
    }

    /// The stored value for a key, inserting the given default if absent.
    pub fn get_or_insert(&mut self, key: K, default: V) -> &mut V {
        self.get_or_insert_with(key, || default)
    }

    /// The value for a key, to change it. If there is none, `make` gives the first one.
    pub fn get_or_insert_with(&mut self, key: K, make: impl FnOnce() -> V) -> &mut V {
        let (hash, place) = self.place(&key);
        let at = match place {
            Some(at) => at,
            None => self.push(hash, key, make()),
        };
        match &mut self.slots[at] {
            Some(slot) => &mut slot.value,
            None => unreachable!("the table knows only slots with an entry"),
        }
    }

    /// The stored value for a borrowed key, owning the key and inserting `default` only if absent.
    pub fn get_or_insert_ref<Q>(&mut self, key: &Q, default: V) -> &mut V
    where
        Q: ?Sized + Hash + Equivalent<K> + ToOwned<Owned = K>,
    {
        self.get_or_insert_ref_with(key, || default)
    }

    /// The value for a borrowed key, owning the key and calling `make` only if absent.
    pub fn get_or_insert_ref_with<Q>(&mut self, key: &Q, make: impl FnOnce() -> V) -> &mut V
    where
        Q: ?Sized + Hash + Equivalent<K> + ToOwned<Owned = K>,
    {
        let (hash, place) = self.place(key);
        let at = match place {
            Some(at) => at,
            None => self.push(hash, key.to_owned(), make()),
        };
        match &mut self.slots[at] {
            Some(slot) => &mut slot.value,
            None => unreachable!("the table knows only slots with an entry"),
        }
    }

    /// Puts an entry behind the others, whose key is not there yet, and gives its place.
    fn push(&mut self, hash: u64, key: K, value: V) -> usize {
        let at = self.slots.len();
        self.slots.push(Some(Slot { hash, key, value }));
        let slots = &self.slots;
        self.places.insert_unique(hash, at, |other| hash_at(slots, *other));
        at
    }
}

impl<K, V, S: BuildHasher> Dict<K, V, S> {
    /// Takes out the entry for a key, and gives its value. The others stay in their order.
    pub fn remove<Q>(&mut self, key: &Q) -> Option<V>
    where
        Q: ?Sized + Hash + Equivalent<K>,
    {
        self.remove_entry(key).map(|(_, value)| value)
    }

    /// Takes out the entry for a key. The others stay in their order.
    pub fn remove_entry<Q>(&mut self, key: &Q) -> Option<(K, V)>
    where
        Q: ?Sized + Hash + Equivalent<K>,
    {
        let (hash, place) = self.place(key);
        self.take(hash, place?)
    }
}

impl<K, V, S> Dict<K, V, S> {
    /// Takes out the entry that came last.
    pub fn pop_last(&mut self) -> Option<(K, V)> {
        self.trim();
        let at = self.slots.len().checked_sub(1)?;
        let taken = self.take(hash_at(&self.slots, at), at);
        self.trim();
        taken
    }

    /// Takes out the entry that came first.
    pub fn pop_first(&mut self) -> Option<(K, V)> {
        let at = self.first;
        if at >= self.slots.len() {
            return None;
        }
        self.take(hash_at(&self.slots, at), at)
    }

    /// Takes out every entry.
    pub fn clear(&mut self) {
        self.slots.clear();
        self.places.clear();
        self.first = 0;
    }

    /// Keeps only the entries for which `is_kept` holds.
    pub fn retain(&mut self, mut is_kept: impl FnMut(&K, &mut V) -> bool) {
        for slot in &mut self.slots {
            if slot.as_mut().is_some_and(|one| !is_kept(&one.key, &mut one.value)) {
                *slot = None;
            }
        }
        self.close_up();
    }

    /// Takes the entry at a place out of the table and out of its slot.
    fn take(&mut self, hash: u64, at: usize) -> Option<(K, V)> {
        if let Ok(place) = self.places.find_entry(hash, |other| *other == at) {
            place.remove();
        }
        self.empty(at).map(|slot| (slot.key, slot.value))
    }
}
