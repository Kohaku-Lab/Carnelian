//! The entries in their order, and the table that finds them.

use std::hash::{BuildHasher, Hash};

use hashbrown::{DefaultHashBuilder, Equivalent, HashTable};

/// How many empty slots are no reason to move the others.
const FEW: usize = 8;

/// Values by their keys, in the order in which the keys came.
///
/// Taking out an entry leaves an empty slot, so the others stay where they are. When more slots are empty than
/// not, all entries move together, which costs no more than what was done to get there.
#[derive(Clone)]
pub struct Dict<K, V, S = DefaultHashBuilder> {
    /// The entries in their order, with an empty slot for each that was taken out.
    pub(super) slots: Vec<Option<Slot<K, V>>>,
    /// No entry stands before this one.
    pub(super) first: usize,
    /// Where the entry for each key stands.
    pub(super) places: HashTable<usize>,
    /// How often entries went to other slots.
    pub(super) moves: usize,
    pub(super) hasher: S,
}

/// An entry.
#[derive(Clone)]
pub(super) struct Slot<K, V> {
    pub hash: u64,
    pub key: K,
    pub value: V,
}

impl<K, V> Dict<K, V> {
    /// A dict without entries.
    pub fn new() -> Self {
        Self::with_capacity(0)
    }

    /// A dict without entries that has room for so many.
    pub fn with_capacity(count: usize) -> Self {
        Self::with_capacity_and_hasher(count, DefaultHashBuilder::default())
    }
}

impl<K, V, S> Dict<K, V, S> {
    /// The same with another way to make a number of a key.
    pub fn with_capacity_and_hasher(count: usize, hasher: S) -> Self {
        Self {
            slots: Vec::with_capacity(count),
            first: 0,
            places: HashTable::with_capacity(count),
            moves: 0,
            hasher,
        }
    }

    /// How many entries there are.
    pub fn len(&self) -> usize {
        self.places.len()
    }

    /// Whether there is no entry.
    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    /// Makes room for so many more entries.
    pub fn reserve(&mut self, more: usize) {
        self.slots.reserve(more);
        let slots = &self.slots;
        self.places.reserve(more, |at| hash_at(slots, *at));
    }

    /// Takes the entry out of a slot, whose place is in the table no more.
    pub(super) fn empty(&mut self, at: usize) -> Option<Slot<K, V>> {
        let taken = self.slots[at].take();

        while self.slots.get(self.first).is_some_and(Option::is_none) {
            self.first += 1;
        }

        if self.slots.len() - self.len() > self.len() + FEW {
            self.close_up();
        }
        taken
    }

    /// Takes away the empty slots behind the last entry.
    pub(super) fn trim(&mut self) {
        while self.slots.last().is_some_and(Option::is_none) {
            self.slots.pop();
        }
        self.first = self.first.min(self.slots.len());
    }

    /// Moves all entries together.
    pub(super) fn close_up(&mut self) {
        self.trim();
        if self.slots.len() > self.len() {
            self.moves += 1;
        }

        self.slots.retain(Option::is_some);
        self.first = 0;
        self.places.clear();

        for (at, slot) in self.slots.iter().enumerate() {
            if let Some(slot) = slot {
                let hash_of = |other: &usize| hash_at(&self.slots, *other);
                self.places.insert_unique(slot.hash, at, hash_of);
            }
        }
    }
}

impl<K, V, S: BuildHasher> Dict<K, V, S> {
    /// The place of the entry for a key, with the number for that key.
    pub(super) fn place<Q>(&self, key: &Q) -> (u64, Option<usize>)
    where
        Q: ?Sized + Hash + Equivalent<K>,
    {
        let hash = self.hasher.hash_one(key);
        let is_it = |at: &usize| is_at(&self.slots, *at, hash, key);
        (hash, self.places.find(hash, is_it).copied())
    }
}

/// The number for the key at a place.
pub(super) fn hash_at<K, V>(slots: &[Option<Slot<K, V>>], at: usize) -> u64 {
    slots[at].as_ref().map_or(0, |slot| slot.hash)
}

/// Whether the entry for a key stands at a place.
pub(super) fn is_at<K, V, Q>(slots: &[Option<Slot<K, V>>], at: usize, hash: u64, key: &Q) -> bool
where
    Q: ?Sized + Equivalent<K>,
{
    slots[at].as_ref().is_some_and(|slot| slot.hash == hash && key.equivalent(&slot.key))
}
