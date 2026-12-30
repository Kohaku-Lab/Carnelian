//! Numbers of containers, and what comes back.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use super::{Changed, Seen};
use crate::shared::plain::{shared, Shared};

/// Rows as a program has them.
type Rows = Shared<Vec<Shared<Vec<i64>>>>;

/// Rows out of an argument.
fn rows(seen: &mut Seen, value: Vec<Vec<i64>>) -> Rows {
    seen.given(|seen| value.into_iter().map(|one| seen.given(|_| one)).collect())
}

/// Rows of a result.
fn gone(seen: &mut Seen, value: Rows) -> Vec<Vec<i64>> {
    seen.gone(value, |all, seen| all.into_iter().map(|one| seen.gone(one, |one, _| one)).collect())
}

#[test]
fn a_row_that_comes_again_has_the_number_of_the_first() {
    let mut seen = Seen::new(true);
    let row = shared(vec![1]);
    let made = shared(vec![row.clone(), shared(vec![2]), row.clone(), row]);

    assert_eq!(gone(&mut seen, made), [vec![1], vec![2], vec![], vec![]]);
    assert_eq!(seen.again(), [(3, 1), (4, 1)]);
}

#[test]
fn a_row_of_an_argument_is_found_in_the_result() {
    let mut seen = Seen::new(true);
    let given = rows(&mut seen, vec![vec![1], vec![2]]);
    let second = given.borrow()[1].clone();
    let made = shared(vec![shared(vec![3]), second]);

    assert_eq!(gone(&mut seen, made), [vec![3], vec![]]);
    assert_eq!(seen.again(), [(5, 2)]);
}

#[test]
fn what_is_in_one_that_comes_again_has_no_number() {
    let mut seen = Seen::new(true);
    let given = rows(&mut seen, vec![vec![1], vec![2]]);
    let last = shared(vec![4]);
    let of_given = gone(&mut seen, given.clone());
    let of_last = seen.gone(last.clone(), |one, _| one);
    let of_last_again = seen.gone(last, |one, _| one);

    assert!(of_given.is_empty() && of_last_again.is_empty());
    assert_eq!(of_last, [4]);
    assert_eq!(seen.again(), [(3, 0), (5, 4)]);
}

#[test]
fn one_without_a_pointer_has_a_number() {
    let mut seen = Seen::new(true);
    assert_eq!(seen.alone(vec![1], |one, _| one), [1]);
    let given = seen.given(|_| vec![2]);
    seen.gone(given, |one: Vec<i64>, _| one);
    assert_eq!(seen.again(), [(2, 1)]);
}

#[test]
fn a_result_that_another_name_has_is_copied() {
    let mut seen = Seen::new(false);
    let one = shared(vec![1]);
    assert_eq!(seen.gone(one.clone(), |one, _| one), [1]);
    assert_eq!((one.borrow().as_slice(), Rc::strong_count(&one)), (&[1][..], 1));
    assert!(seen.again().is_empty());
}

#[test]
fn a_change_comes_back_also_where_the_call_stops() {
    let mut items = vec![1];
    {
        let mut seen = Seen::new(false);
        let changed = Changed::new(&mut items, &mut seen);
        changed.now().borrow_mut().push(2);
    }
    assert_eq!(items, [1, 2]);

    let stopped = catch_unwind(AssertUnwindSafe(|| {
        let mut seen = Seen::new(false);
        let changed = Changed::new(&mut items, &mut seen);
        let mut now = changed.now().borrow_mut();
        now.push(3);
        panic!("in the middle");
    }));
    assert!(stopped.is_err());
    assert_eq!(items, [1, 2, 3]);
}
