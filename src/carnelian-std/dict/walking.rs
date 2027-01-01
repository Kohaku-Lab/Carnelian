//! Going through the entries, from the first or from the last.

use std::iter::FusedIterator;

use crate::dict::slots::Slot;
use crate::dict::Dict;

/// Declares an iterator over the slots, which steps over the empty ones and knows how many entries are left.
macro_rules! walk {
    ($(#[$doc:meta])* $name:ident<$($life:lifetime)?>, $slots:ty, $item:ty, $of:expr) => {
        $(#[$doc])*
        /// It knows how many are left, and goes from both ends.
        pub struct $name<$($life,)? K, V> {
            slots: $slots,
            left: usize,
        }

        impl<$($life,)? K, V> Iterator for $name<$($life,)? K, V> {
            type Item = $item;

            fn next(&mut self) -> Option<Self::Item> {
                let slot = self.slots.by_ref().flatten().next()?;
                self.left -= 1;
                Some($of(slot))
            }

            fn size_hint(&self) -> (usize, Option<usize>) {
                (self.left, Some(self.left))
            }
        }

        impl<$($life,)? K, V> DoubleEndedIterator for $name<$($life,)? K, V> {
            fn next_back(&mut self) -> Option<Self::Item> {
                let slot = self.slots.by_ref().rev().flatten().next()?;
                self.left -= 1;
                Some($of(slot))
            }
        }

        impl<$($life,)? K, V> ExactSizeIterator for $name<$($life,)? K, V> {}
        impl<$($life,)? K, V> FusedIterator for $name<$($life,)? K, V> {}
    };
}

/// The slots of a dict that is looked at.
type Seen<'a, K, V> = std::slice::Iter<'a, Option<Slot<K, V>>>;
/// The slots of a dict that changes.
type SeenMut<'a, K, V> = std::slice::IterMut<'a, Option<Slot<K, V>>>;
/// The slots of a dict that is used up.
type Owned<K, V> = std::vec::IntoIter<Option<Slot<K, V>>>;

walk!(
    /// Each key with its value.
    Iter<'a>, Seen<'a, K, V>, (&'a K, &'a V), |slot: &'a Slot<K, V>| (&slot.key, &slot.value)
);
walk!(
    /// Each key.
    Keys<'a>, Seen<'a, K, V>, &'a K, |slot: &'a Slot<K, V>| &slot.key
);
walk!(
    /// Each value.
    Values<'a>, Seen<'a, K, V>, &'a V, |slot: &'a Slot<K, V>| &slot.value
);
walk!(
    /// Each key with its value, to change that.
    IterMut<'a>, SeenMut<'a, K, V>, (&'a K, &'a mut V),
    |slot: &'a mut Slot<K, V>| (&slot.key, &mut slot.value)
);
walk!(
    /// Each value, to change it.
    ValuesMut<'a>, SeenMut<'a, K, V>, &'a mut V, |slot: &'a mut Slot<K, V>| &mut slot.value
);
walk!(
    /// Each key with its value, out of a dict that is used up.
    IntoIter<>, Owned<K, V>, (K, V), |slot: Slot<K, V>| (slot.key, slot.value)
);
walk!(
    /// Each key, out of a dict that is used up.
    IntoKeys<>, Owned<K, V>, K, |slot: Slot<K, V>| slot.key
);
walk!(
    /// Each value, out of a dict that is used up.
    IntoValues<>, Owned<K, V>, V, |slot: Slot<K, V>| slot.value
);

impl<K, V, S> Dict<K, V, S> {
    /// Each key with its value.
    pub fn iter(&self) -> Iter<'_, K, V> {
        Iter { slots: self.slots[self.first..].iter(), left: self.len() }
    }

    /// Each key with its value, to change that.
    pub fn iter_mut(&mut self) -> IterMut<'_, K, V> {
        let left = self.len();
        IterMut { slots: self.slots[self.first..].iter_mut(), left }
    }

    /// Each key.
    pub fn keys(&self) -> Keys<'_, K, V> {
        Keys { slots: self.slots[self.first..].iter(), left: self.len() }
    }

    /// Each value.
    pub fn values(&self) -> Values<'_, K, V> {
        Values { slots: self.slots[self.first..].iter(), left: self.len() }
    }

    /// Each value, to change it.
    pub fn values_mut(&mut self) -> ValuesMut<'_, K, V> {
        let left = self.len();
        ValuesMut { slots: self.slots[self.first..].iter_mut(), left }
    }

    /// Each key, out of the dict.
    pub fn into_keys(self) -> IntoKeys<K, V> {
        IntoKeys { left: self.len(), slots: self.slots.into_iter() }
    }

    /// Each value, out of the dict.
    pub fn into_values(self) -> IntoValues<K, V> {
        IntoValues { left: self.len(), slots: self.slots.into_iter() }
    }
}

impl<K, V> Clone for Iter<'_, K, V> {
    fn clone(&self) -> Self {
        Self { slots: self.slots.clone(), left: self.left }
    }
}

impl<K, V> Clone for Keys<'_, K, V> {
    fn clone(&self) -> Self {
        Self { slots: self.slots.clone(), left: self.left }
    }
}

impl<K, V> Clone for Values<'_, K, V> {
    fn clone(&self) -> Self {
        Self { slots: self.slots.clone(), left: self.left }
    }
}

impl<K, V, S> IntoIterator for Dict<K, V, S> {
    type Item = (K, V);
    type IntoIter = IntoIter<K, V>;

    fn into_iter(self) -> Self::IntoIter {
        IntoIter { left: self.len(), slots: self.slots.into_iter() }
    }
}

impl<'a, K, V, S> IntoIterator for &'a Dict<K, V, S> {
    type Item = (&'a K, &'a V);
    type IntoIter = Iter<'a, K, V>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, K, V, S> IntoIterator for &'a mut Dict<K, V, S> {
    type Item = (&'a K, &'a mut V);
    type IntoIter = IterMut<'a, K, V>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

/// Where somebody is who goes through a dict, and what the dict was like at the start.
pub struct Walk {
    /// The slot that is next.
    at: usize,
    back: bool,
    /// How many entries may still come.
    left: usize,
    count: usize,
    moves: usize,
}

/// Entries came or went, so that nobody can say which one is next.
#[derive(Debug, PartialEq, Eq)]
pub struct Changed;

impl<K, V, S> Dict<K, V, S> {
    /// Begins at the first entry.
    pub fn walk(&self) -> Walk {
        let count = self.len();
        Walk { at: 0, back: false, left: count, count, moves: self.moves }
    }

    /// Begins after the last entry and steps backwards over the same live slots.
    pub fn walk_back(&self) -> Walk {
        Walk { at: self.slots.len(), back: true, ..self.walk() }
    }

    /// The next entry. One that took the place of another is an entry like all others.
    pub fn next_of(&self, walk: &mut Walk) -> Result<Option<(&K, &V)>, Changed> {
        if (self.len(), self.moves) != (walk.count, walk.moves) {
            return Err(Changed);
        }

        let slots = self.slots.iter().enumerate();
        let entry = if walk.back {
            slots.take(walk.at).rev().find(|(_, slot)| slot.is_some())
        } else {
            slots.skip(walk.at).find(|(_, slot)| slot.is_some())
        };
        let Some((at, Some(slot))) = entry else { return Ok(None) };

        // There were not so many at the start.
        walk.left = walk.left.checked_sub(1).ok_or(Changed)?;
        walk.at = if walk.back { at } else { at + 1 };
        Ok(Some((&slot.key, &slot.value)))
    }
}
