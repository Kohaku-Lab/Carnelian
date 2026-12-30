//! Names that come and go.

use std::cell::{Ref, RefMut};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use crate::own::tests::{moves, stop, LINE};
use crate::own::{moving, At, Entry, Field, Item, Root, Trail};
use crate::Dict;

/// A pointer or a key that cannot be copied.
#[derive(Debug, PartialEq, Eq, Hash)]
struct Uncopied<P>(P);

impl<P> Clone for Uncopied<P> {
    fn clone(&self) -> Self {
        panic!("{LINE}: no copy")
    }
}

impl<T, P: At<T>> At<T> for Uncopied<P> {
    fn borrow(&self) -> Ref<'_, T> {
        self.0.borrow()
    }

    fn borrow_mut(&self) -> RefMut<'_, T> {
        self.0.borrow_mut()
    }

    fn trail(&self) -> Option<Trail<'_>> {
        self.0.trail()
    }
}

/// Whether nothing is noted at `of` after a copy of a name for a part of it failed.
fn frees_after_a_failed_copy<T>(of: &Root<T>, name: impl Clone) -> bool {
    let said = stop(|| name.clone());
    assert_eq!(said.as_deref(), Some("a.crn:7: no copy"));
    drop(name);
    !moves(|| moving::anything(of, LINE))
}

#[test]
fn a_name_changes_what_it_stands_for() {
    let list = Root::new(vec![1, 2, 3]);
    let (one, same) = (Item::new(&list, -1, LINE), Item::new(&list, 2, LINE));

    *one.borrow_mut() += 5;
    assert_eq!((*same.borrow(), list.borrow().clone()), (8, vec![1, 2, 8]));
}

#[test]
fn a_number_from_the_end_stays_the_same_item() {
    let list = Root::new(vec![1, 2]);
    let last = Item::new(&list, -1, LINE);

    list.borrow_mut().push(3);
    assert_eq!(*last.borrow(), 2);
}

#[test]
fn what_is_not_there_gets_no_name() {
    let list = Root::new(vec![1, 2]);
    let dict: Rc<Root<Dict<String, i64>>> = Root::new(Dict::new());

    for at in [2, -3, i64::MAX, i64::MIN] {
        let said = format!("a.crn:7: there is no item {at} in a list of 2");
        assert_eq!(stop(|| Item::new(&list, at, LINE)), Some(said));
    }
    let said = stop(|| Entry::new(&dict, "a".to_owned(), LINE));
    assert_eq!(said.as_deref(), Some("a.crn:7: there is no key \"a\""));
    assert!(!moves(|| moving::anything(&list, LINE)) && !moves(|| moving::anything(&dict, LINE)));
}

#[test]
fn the_last_of_several_names_frees_the_place() {
    let list = Root::new(vec![1, 2]);
    let one = Item::new(&list, 0, LINE);
    let other = one.clone();

    drop(one);
    assert!(moves(|| moving::anything(&list, LINE)));
    drop(other);
    assert!(!moves(|| moving::anything(&list, LINE)));
}

#[test]
fn names_come_and_go_in_any_order() {
    let list = Root::new((0..8).collect::<Vec<i64>>());
    let mut names: Vec<_> = (0..8).map(|at| Item::new(&list, at, LINE)).collect();
    [5, 0, 3].into_iter().for_each(|at| drop(names.remove(at)));
    names.extend([6, 6].map(|at| Item::new(&list, at, LINE)));

    // 0, 4 and 5 lost theirs, and 6 has three.
    let named: Vec<i64> =
        (0..8).filter(|at| moves(|| moving::items(&list, &[*at], LINE))).collect();
    assert_eq!(named, [1, 2, 3, 6, 7]);
    names.clear();
    assert!(!moves(|| moving::anything(&list, LINE)));
}

#[test]
fn a_stop_in_between_frees_the_names() {
    let list = Root::new(vec![1, 2]);
    let said = stop(|| {
        let _name = Item::new(&list, 0, LINE);
        panic!("{LINE}: something else");
    });

    assert_eq!(said.as_deref(), Some("a.crn:7: something else"));
    assert!(!moves(|| moving::anything(&list, LINE)));
}

#[test]
fn a_name_outlives_the_variable_of_its_list() {
    let mut list = Root::new(vec![1]);
    let name = Item::new(list.clone(), 0, LINE);
    list = Root::new(vec![9]);

    *name.borrow_mut() += 1;
    assert_eq!((*name.borrow(), list.borrow()[0]), (2, 9));
    assert!(!moves(|| moving::anything(&list, LINE)));
}

#[test]
fn a_copy_that_fails_notes_nothing() {
    let list = Root::new(vec![1]);
    let item = Item::new(Uncopied(&*list), 0, LINE);
    assert!(frees_after_a_failed_copy(&list, item));

    let field = Field::new(Uncopied(&*list), "all", |all| all, |all| all);
    assert!(frees_after_a_failed_copy(&list, field));

    let dict = Root::new(Dict::from_iter([(1, 10)]));
    assert!(frees_after_a_failed_copy(&dict, Entry::new(Uncopied(&*dict), 1, LINE)));

    let dict = Root::new(Dict::from_iter([(Uncopied(1), 10)]));
    assert!(frees_after_a_failed_copy(&dict, Entry::new(&*dict, Uncopied(1), LINE)));
}

#[test]
fn nothing_gets_a_name_while_something_is_put_there() {
    let (one, list) = (Root::new((1, 2)), Root::new(vec![1]));
    let dict = Root::new(Dict::from_iter([(1, 10)]));
    let stops = |run: &dyn Fn()| catch_unwind(AssertUnwindSafe(run)).is_err();
    let field = || drop(Field::new(&one, "first", |one| &one.0, |one| &mut one.0));
    let item = || drop(Item::new(&list, 0, LINE));
    let entry = || drop(Entry::new(&dict, 1, LINE));

    let put = (
        moving::field(&one, "first", LINE),
        moving::items(&list, &[0], LINE),
        moving::key(&dict, &1, LINE),
    );
    assert!(stops(&field) && stops(&item) && stops(&entry));
    drop(put);
    assert!(!stops(&field) && !stops(&item) && !stops(&entry));
}
