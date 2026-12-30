//! Serde maps and sequences in insertion order.

use std::fmt;
use std::hash::{BuildHasher, Hash};
use std::marker::PhantomData;

use serde::de::{MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{Dict, Set};

impl<K: Serialize, V: Serialize, S> Serialize for Dict<K, V, S> {
    /// Writes the entries in their original order.
    fn serialize<W: Serializer>(&self, writer: W) -> Result<W::Ok, W::Error> {
        writer.collect_map(self.iter())
    }
}

impl<T: Serialize, S> Serialize for Set<T, S> {
    /// Writes the members in their original order.
    fn serialize<W: Serializer>(&self, writer: W) -> Result<W::Ok, W::Error> {
        writer.collect_seq(self.iter())
    }
}

/// Reads one collection with the key or member type its caller requests.
struct Read<T>(PhantomData<T>);

impl<'de, K, V, S> Visitor<'de> for Read<Dict<K, V, S>>
where
    K: Deserialize<'de> + Hash + Eq,
    V: Deserialize<'de>,
    S: BuildHasher + Default,
{
    /// The resulting dictionary.
    type Value = Dict<K, V, S>;

    /// The shape expected in the input.
    fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("a map")
    }

    /// Reads entries in order, updating existing keys in place.
    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
        let mut entries = Dict::with_capacity_and_hasher(0, S::default());
        while let Some((key, value)) = map.next_entry()? {
            entries.insert(key, value);
        }
        Ok(entries)
    }
}

impl<'de, T, S> Visitor<'de> for Read<Set<T, S>>
where
    T: Deserialize<'de> + Hash + Eq,
    S: BuildHasher + Default,
{
    /// The resulting set.
    type Value = Set<T, S>;

    /// The shape expected in the input.
    fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("a sequence")
    }

    /// Reads distinct members in order of first occurrence.
    fn visit_seq<M: SeqAccess<'de>>(self, mut seq: M) -> Result<Self::Value, M::Error> {
        let mut members = Set::with_capacity_and_hasher(0, S::default());
        while let Some(value) = seq.next_element()? {
            members.insert(value);
        }
        Ok(members)
    }
}

impl<'de, K, V, S> Deserialize<'de> for Dict<K, V, S>
where
    K: Deserialize<'de> + Hash + Eq,
    V: Deserialize<'de>,
    S: BuildHasher + Default,
{
    /// Reads a map into a dictionary.
    fn deserialize<D: Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        input.deserialize_map(Read::<Self>(PhantomData))
    }
}

impl<'de, T, S> Deserialize<'de> for Set<T, S>
where
    T: Deserialize<'de> + Hash + Eq,
    S: BuildHasher + Default,
{
    /// Reads a sequence into a set.
    fn deserialize<D: Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        input.deserialize_seq(Read::<Self>(PhantomData))
    }
}
