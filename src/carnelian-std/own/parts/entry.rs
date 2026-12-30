//! Names for the values of a dict.

use std::fmt::Debug;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::marker::PhantomData;

use crate::own::at::At;
use crate::own::guards::{Changing, Looking};
use crate::own::parts::item::named;
use crate::own::parts::names::{Number, Step, Trail};
use crate::Dict;

/// A name for the value that stands right in a dict, which is at `dict`, under a key.
///
/// The name finds the value by the key again. So the key has to stay as it is, and only a key that is `Sync` gets
/// a name: a pointer to an object, whose fields can change, is not.
///
/// ```
/// use carnelian_std::own::{Entry, Root};
/// let dict = Root::new(carnelian_std::Dict::from_iter([(1, 10)]));
/// Entry::new(&dict, 1, "a.crn:7");
/// ```
///
/// ```compile_fail,E0277
/// use carnelian_std::own::{Entry, Root};
/// let key = std::rc::Rc::new(1);
/// let dict = Root::new(carnelian_std::Dict::from_iter([(key.clone(), 10)]));
/// Entry::new(&dict, key, "a.crn:7");
/// ```
#[derive(Debug)]
pub struct Entry<O: At<Dict<K, V>>, K: Hash + Eq, V> {
    dict: O,
    key: K,
    number: Number,
    kind: PhantomData<fn() -> V>,
}

impl<O: At<Dict<K, V>>, K: Hash + Eq + Debug + Sync, V> Entry<O, K, V> {
    /// A name for the value under a key, or a stop at `line`.
    #[inline]
    pub fn new(dict: O, key: K, line: &str) -> Self {
        if dict.borrow().get(&key).is_none() {
            panic!("{line}: there is no key {key:?}");
        }

        let number = named(dict.trail()).name(step_to(&key));
        Self { dict, key, number, kind: PhantomData }
    }
}

/// The step to the value under a key.
#[inline]
pub(in crate::own) fn step_to(key: &(impl Hash + ?Sized)) -> Step {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    Step::Key(hasher.finish())
}

impl<O: At<Dict<K, V>>, K: Hash + Eq, V> At<V> for Entry<O, K, V> {
    #[inline]
    fn borrow(&self) -> Looking<'_, V> {
        Looking::map(self.dict.borrow(), |all| {
            all.get(&self.key).expect("an entry with a name stays in its dict")
        })
    }

    #[inline]
    fn borrow_mut(&self) -> Changing<'_, V> {
        Changing::map(self.dict.borrow_mut(), |all| {
            all.get_mut(&self.key).expect("an entry with a name stays in its dict")
        })
    }

    #[inline]
    fn trail(&self) -> Option<Trail<'_>> {
        self.dict.trail().map(|trail| trail.at(self.number))
    }
}

impl<O: At<Dict<K, V>> + Clone, K: Hash + Eq + Clone, V> Clone for Entry<O, K, V> {
    #[inline]
    fn clone(&self) -> Self {
        let (dict, key) = (self.dict.clone(), self.key.clone());
        named(self.dict.trail()).again(self.number);
        Self { dict, key, number: self.number, kind: PhantomData }
    }
}

impl<O: At<Dict<K, V>>, K: Hash + Eq, V> Drop for Entry<O, K, V> {
    #[inline]
    fn drop(&mut self) {
        // Who is elsewhere leaves the name there, and what it stands for never moves.
        if let Some(trail) = self.dict.trail() {
            trail.done(self.number);
        }
    }
}
