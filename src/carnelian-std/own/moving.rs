//! What is asked before something moves: whether a name still stands for it, or for a part of it.
//!
//! Each of these gives the thing to change it, or stops at `line`. A name of Python does not stop
//! it, and ends. Adding an item at the end of a list, or a key to a dict, moves nothing and needs
//! none of them.

use std::hash::Hash;
use std::ops::Range;

use crate::own::at::At;
use crate::own::guards::Changing;
use crate::own::parts::{place, step_to, Step};
use crate::{Dict, Equivalent};

/// To move or replace anything in it: `sort`, `reverse`, `clear`, and lending it as `&mut` to a function that may
/// do so.
pub fn anything<'a, T: ?Sized>(of: &'a (impl At<T> + ?Sized), line: &str) -> Changing<'a, T> {
    unless(of, line, |_| true)
}

/// To put another thing into the field `name`.
pub fn field<'a, T>(
    of: &'a (impl At<T> + ?Sized),
    name: &'static str,
    line: &str,
) -> Changing<'a, T> {
    unless(of, line, |step| step == Step::Field(name))
}

/// To move the item `at` and all behind it: `insert`, `pop`, `remove` and `del`.
pub fn from_item<'a, T>(
    list: &'a (impl At<Vec<T>> + ?Sized),
    at: i64,
    line: &str,
) -> Changing<'a, Vec<T>> {
    let len = list.borrow().len() as i64;
    let first = (if at < 0 { at + len } else { at }).max(0) as usize;
    unless(list, line, |step| matches!(step, Step::Item(item) if item >= first))
}

/// To put other things where these items are, and leave all others: `xs[at] = x`, and a slice with a step.
pub fn items<'a, T>(
    list: &'a (impl At<Vec<T>> + ?Sized),
    all: &[i64],
    line: &str,
) -> Changing<'a, Vec<T>> {
    let len = list.borrow().len();
    let is_one = |item| all.iter().any(|at| place(*at, len) == Some(item));
    unless(list, line, |step| matches!(step, Step::Item(item) if is_one(item)))
}

/// To let two items change places. An item that does so with itself stays.
pub fn swapped<'a, T>(
    list: &'a (impl At<Vec<T>> + ?Sized),
    first: i64,
    second: i64,
    line: &str,
) -> Changing<'a, Vec<T>> {
    let len = list.borrow().len();
    let (one, other) = (place(first, len), place(second, len));

    // Where one of them is missing, whoever asks stops.
    match one == other || one.is_none() || other.is_none() {
        true => list.borrow_mut(),
        false => items(list, &[first, second], line),
    }
}

/// To put `count` new items where a stretch is. Those behind it stay when that is as long.
pub fn stretch<'a, T>(
    list: &'a (impl At<Vec<T>> + ?Sized),
    of: Range<usize>,
    count: usize,
    line: &str,
) -> Changing<'a, Vec<T>> {
    let end = if count == of.len() { of.end } else { usize::MAX };
    unless(list, line, |step| matches!(step, Step::Item(at) if (of.start..end).contains(&at)))
}

/// To replace the value under a key or take it out. The others stay under theirs.
pub fn key<'a, K: Hash + Eq, V, Q: Hash + Equivalent<K> + ?Sized>(
    dict: &'a (impl At<Dict<K, V>> + ?Sized),
    key: &Q,
    line: &str,
) -> Changing<'a, Dict<K, V>> {
    let moved = step_to(key);
    unless(dict, line, |step| step == moved)
}

/// The same for several keys: `update` and `|=`.
pub fn keys<'a, 'k, K: Hash + Eq + 'k, V>(
    dict: &'a (impl At<Dict<K, V>> + ?Sized),
    all: impl IntoIterator<Item = &'k K>,
    line: &str,
) -> Changing<'a, Dict<K, V>> {
    let moved: Vec<Step> = all.into_iter().map(|key| step_to(key)).collect();
    unless(dict, line, |step| moved.contains(&step))
}

/// To take out the last entry: `popitem`.
pub fn last_entry<'a, K: Hash + Eq, V>(
    dict: &'a (impl At<Dict<K, V>> + ?Sized),
    line: &str,
) -> Changing<'a, Dict<K, V>> {
    let last = dict.borrow().keys().next_back().map(|key| step_to(key));
    unless(dict, line, |step| Some(step) == last)
}

/// The thing to change it, or a stop when a name goes through it by a step for which `moves` holds.
fn unless<'a, T: ?Sized>(
    of: &'a (impl At<T> + ?Sized),
    line: &str,
    moves: impl Fn(Step) -> bool,
) -> Changing<'a, T> {
    let trail = of.trail();
    if trail.is_some_and(|trail| trail.has(&moves)) {
        panic!("{line}: this would move what a name still stands for");
    }

    // All that can stop is over before a name of Python ends.
    let inside = of.borrow_mut();
    #[cfg(feature = "python")]
    if let Some(trail) = trail {
        trail.end(moves, line);
    }
    inside
}
