//! To the type of the crate indexmap, and back, for code that uses that.

use std::hash::{BuildHasher, Hash};

use indexmap::IndexMap;

use crate::dict::Dict;

impl<K: Hash + Eq, V, S, T: BuildHasher + Default> From<Dict<K, V, S>> for IndexMap<K, V, T> {
    fn from(dict: Dict<K, V, S>) -> Self {
        dict.into_iter().collect()
    }
}

impl<K: Hash + Eq, V, S, T: BuildHasher + Default> From<IndexMap<K, V, S>> for Dict<K, V, T> {
    fn from(map: IndexMap<K, V, S>) -> Self {
        map.into_iter().collect()
    }
}
