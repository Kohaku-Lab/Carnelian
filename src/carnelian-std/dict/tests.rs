use std::hash::{BuildHasherDefault, Hasher};
use std::time::Instant;

use crate::{Changed, Dict};

/// Gives every key the same number, so that all of them meet in the table.
#[derive(Default)]
struct Same;

impl Hasher for Same {
    fn write(&mut self, _: &[u8]) {}

    fn finish(&self) -> u64 {
        7
    }
}

/// Numbers that look random, and are the same every time.
fn next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

/// Does the same to a dict and to a list of entries, and compares them after each step.
fn compare<S: std::hash::BuildHasher + Default>(seed: u64, steps: usize, keys: u64) {
    let mut state = seed;
    let mut dict: Dict<u64, u64, S> = Dict::default();
    let mut list: Vec<(u64, u64)> = Vec::new();

    for step in 0..steps {
        let key = next(&mut state) % keys;
        let at = list.iter().position(|(one, _)| *one == key);

        match next(&mut state) % 10 {
            0..=3 => {
                let old = at.map(|at| std::mem::replace(&mut list[at].1, step as u64));
                if at.is_none() {
                    list.push((key, step as u64));
                }
                assert_eq!(dict.insert(key, step as u64), old);
            }

            4..=6 => assert_eq!(dict.remove(&key), at.map(|at| list.remove(at).1)),
            7 => {
                let first = (!list.is_empty()).then(|| list.remove(0));
                assert_eq!(dict.pop_first(), first);
            }

            8 => assert_eq!(dict.pop_last(), list.pop()),
            _ => {
                let most = next(&mut state) % 50;
                if most == 0 {
                    dict.retain(|key, _| key % 3 != 0);
                    list.retain(|(key, _)| key % 3 != 0);
                }

                if let Some(value) = dict.get_mut(&key) {
                    *value += 1;
                }
                if let Some(at) = list.iter().position(|(one, _)| *one == key) {
                    list[at].1 += 1;
                }
            }
        }

        assert_eq!(dict.len(), list.len());
        assert!(dict.iter().map(|(key, value)| (*key, *value)).eq(list.iter().copied()));
        assert!(dict.keys().rev().eq(list.iter().rev().map(|(key, _)| key)));
        assert_eq!(dict.get(&key), list.iter().find(|(one, _)| *one == key).map(|(_, one)| one));
    }
    assert!(dict.into_iter().eq(list));
}

#[test]
fn it_does_what_a_list_of_entries_does() {
    for seed in 1..=40 {
        compare::<hashbrown::DefaultHashBuilder>(seed, 400, 12 + seed * 5);
        compare::<std::hash::RandomState>(seed, 400, 12 + seed * 5);
        compare::<BuildHasherDefault<Same>>(seed, 200, 20);
    }
}

#[test]
fn a_key_keeps_its_place_until_it_is_taken_out() {
    let mut dict = Dict::from([("a", 1), ("b", 2), ("c", 3)]);
    dict.insert("a", 4);
    assert_eq!(format!("{dict:?}"), r#"{"a": 4, "b": 2, "c": 3}"#);

    dict.remove("a");
    dict.insert("a", 5);
    assert_eq!(format!("{dict:?}"), r#"{"b": 2, "c": 3, "a": 5}"#);
    assert_eq!(dict["a"], 5);
    *dict.get_or_insert_with("d", || 0) += 1;
    assert_eq!(dict.iter().next_back(), Some((&"d", &1)));

    let mut owned: Dict<String, Vec<i64>> = Dict::new();
    owned.get_or_insert_ref_with("a", Vec::new).push(1);
    owned.get_or_insert_ref_with("a", || panic!("existing key should not call make")).push(2);
    assert_eq!(owned.get("a"), Some(&vec![1, 2]));
    *owned.get_or_insert_ref("b", vec![3]) = vec![4];
    assert_eq!(owned.get("b"), Some(&vec![4]));
}

#[test]
fn the_order_says_nothing_about_being_equal() {
    let (one, other) = (Dict::from([(1, "a"), (2, "b")]), Dict::from([(2, "b"), (1, "a")]));
    assert_eq!(one, other);
    assert_ne!(one, Dict::from([(1, "a"), (2, "c")]));
    assert_ne!(one, Dict::from([(1, "a"), (3, "b")]));
    assert_ne!(one, Dict::from([(1, "a")]));
}

#[test]
fn two_dicts_join_with_the_second_winning() {
    let (one, other) = (Dict::from([("a", 1), ("b", 2)]), Dict::from([("b", 20), ("c", 3)]));
    assert_eq!(format!("{:?}", &one | &other), r#"{"a": 1, "b": 20, "c": 3}"#);
}

#[test]
fn an_entry_goes_in_the_same_time_wherever_it_stands() {
    /// How long it takes to fill a dict and to take everything out from the front.
    fn seconds(count: u64) -> f64 {
        let begin = Instant::now();
        let mut dict: Dict<u64, u64> = (0..count).map(|key| (key, key)).collect();
        for key in 0..count {
            assert_eq!(dict.keys().next(), Some(&key));
            dict.remove(&key);
        }
        begin.elapsed().as_secs_f64()
    }

    // Where the others move each time, ten times as many take a hundred times as long.
    let few = (0..3).map(|_| seconds(20_000)).fold(f64::MAX, f64::min);
    let many = (0..3).map(|_| seconds(200_000)).fold(f64::MAX, f64::min);
    assert!(many < few * 40.0, "{few} s and {many} s");
}

/// The keys that come when `change` runs after each, and whether something came or went.
fn walked(count: u64, change: impl Fn(&mut Dict<u64, ()>, u64)) -> (Vec<u64>, bool) {
    let mut dict: Dict<u64, ()> = (0..count).map(|key| (key, ())).collect();
    let mut walk = dict.walk();
    let mut keys = Vec::new();

    loop {
        match dict.next_of(&mut walk) {
            Ok(Some((key, ()))) => keys.push(*key),
            Ok(None) => return (keys, false),
            Err(Changed) => return (keys, true),
        }
        change(&mut dict, keys[keys.len() - 1]);
    }
}

#[test]
fn a_walk_goes_on_while_nothing_comes_or_goes() {
    assert_eq!(walked(3, |_, _| {}), (vec![0, 1, 2], false));
    assert_eq!(walked(0, |_, _| {}), (vec![], false));
    let puts = |dict: &mut Dict<u64, ()>, key| assert!(dict.insert(key, ()).is_some());
    assert_eq!(walked(3, puts), (vec![0, 1, 2], false));

    // One comes and goes again, more often than empty slots may stay.
    let comes_and_goes = |dict: &mut Dict<u64, ()>, _| {
        for _ in 0..9 {
            dict.insert(100, ());
            dict.remove(&100);
        }
    };
    assert_eq!(walked(30, comes_and_goes), ((0..30).collect(), false));
}

#[test]
fn a_walk_ends_when_something_comes_or_goes() {
    let comes = |dict: &mut Dict<u64, ()>, key| assert!(dict.insert(key + 100, ()).is_none());
    assert_eq!(walked(3, comes), (vec![0], true));
    let goes = |dict: &mut Dict<u64, ()>, key| assert!(dict.remove(&key).is_some());
    assert_eq!(walked(1, goes), (vec![0], true));

    // Another one takes the place of the last, and comes too.
    let swaps_last = |dict: &mut Dict<u64, ()>, key| {
        if key == 1 {
            dict.remove(&2);
            dict.insert(7, ());
        }
    };
    assert_eq!(walked(3, swaps_last), (vec![0, 1, 7], false));

    // This would never end.
    let swaps_all = |dict: &mut Dict<u64, ()>, key| {
        dict.remove(&key);
        dict.insert(key + 100, ());
    };
    assert_eq!(walked(3, swaps_all), (vec![0, 1, 2], true));
    assert!(walked(30, swaps_all).1);
}

#[test]
fn an_entry_can_be_taken_from_both_ends() {
    let mut dict: Dict<u64, ()> = (0..4).map(|key| (key, ())).collect();
    dict.remove(&3);
    dict.remove(&0);
    assert_eq!(dict.pop_last(), Some((2, ())));
    assert_eq!(dict.pop_last(), Some((1, ())));
    assert_eq!((dict.pop_last(), dict.iter().next()), (None, None));

    dict.insert(5, ());
    assert_eq!(dict.pop_first(), Some((5, ())));
}
