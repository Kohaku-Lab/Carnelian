//! Things with parts that stand right inside of them, and the names for these.

use super::{attached, hand_over, stops, while_detached};
use crate::own::python::{shared as whole, Shared as Whole};
use crate::own::{moving, At, Changing, Field, Given, Item, LentMut, Looking, Trail};
use crate::shared::python::shared;

/// Where all of this stands.
const LINE: &str = "a.crn:7";

/// Something with a list right in it.
#[derive(Debug, PartialEq)]
struct Team {
    rows: Vec<i64>,
}

/// A team with two rows.
fn team() -> Whole<Team> {
    whole(Team { rows: vec![1, 2] })
}

/// A name for the rows of a team.
fn rows<O: At<Team>>(of: O) -> Field<O, Team, Vec<i64>> {
    Field::new(of, "rows", |team| &team.rows, |team| &mut team.rows)
}

/// Whether a name keeps everything in it where it is.
fn is_held<T>(of: &Whole<T>) -> bool {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(moving::anything(of, LINE))))
        .is_err()
}

#[test]
fn a_name_for_a_part_changes_it_and_keeps_it_there() {
    attached(|_| {
        let team = team();
        let name = Item::new(rows(team.clone()), -1, LINE);
        *name.borrow_mut() += 5;
        assert_eq!(team.borrow().rows, [1, 7]);

        let moves = || drop(moving::anything(&team, LINE));
        assert!(stops("a.crn:7: this would move", moves));
        hand_over(|| assert!(stops("a.crn:7: this would move", moves)));

        drop(name);
        moves();
    });
}

#[test]
fn a_detached_thread_can_do_nothing_with_them() {
    attached(|py| {
        let team = team();
        let list = shared(vec![1]);
        let name = Item::new(rows(team.clone()), 0, LINE);

        py.detach(|| {
            assert!(stops("not attached", || drop(At::borrow(&list))));
            assert!(stops("not attached", || drop(At::borrow_mut(&list))));
            assert!(stops("not attached", || drop(team.borrow())));
            assert!(stops("not attached", || drop(name.borrow_mut())));
            assert!(stops("not attached", || drop(name.clone())));
            assert!(stops("not attached", || drop(moving::anything(&team, LINE))));
        });
        assert_eq!((*name.borrow(), At::borrow(&list).len()), (1, 1));
    });
}

#[test]
fn a_name_dropped_while_detached_stays_known() {
    attached(|py| {
        let team = team();
        let name = Item::new(rows(team.clone()), 0, LINE);
        py.detach(move || drop(name));

        assert!(is_held(&team));
        assert_eq!(team.borrow().rows, [1, 2]);
    });
}

#[test]
fn a_borrow_that_ends_while_detached_stays() {
    attached(|py| {
        let team = team();
        let part = Looking::map(team.borrow(), |team| &team.rows);
        while_detached(py, || drop(part));
        assert_eq!(team.borrow().rows.len(), 2);
        assert!(stops("still borrowed", || drop(team.borrow_mut())));

        let list = shared(vec![1]);
        let all = At::borrow_mut(&list);
        while_detached(py, || drop(all));
        assert!(stops("still being changed", || drop(At::borrow(&list))));
    });
}

#[test]
fn a_part_is_not_taken_of_a_borrow_while_detached() {
    attached(|py| {
        let team = team();
        let all = team.borrow();
        let part = || drop(Looking::map(all, |team| &team.rows));
        while_detached(py, || assert!(stops("not attached", part)));
    });
}

#[test]
fn what_is_lent_of_it_ends_without_a_question() {
    attached(|py| {
        let mut rows = vec![1, 2];
        py.detach(|| {
            let lent = LentMut::new(&mut rows);
            *Item::new(&lent, 0, LINE).borrow_mut() += 1;
            assert_eq!(*lent.borrow(), [2, 2]);
            drop(lent.borrow_mut());
        });
    });
}

#[test]
fn it_is_given_only_alone_and_compares_by_what_is_in_it() {
    attached(|py| {
        let (one, second) = (team(), team());
        assert!(one == second && format!("{one:?}").contains("rows: [1, 2]"));
        assert!(py.detach(|| format!("{one:?}")).contains("<borrowed>"));

        let other = one.clone();
        assert!(stops("a.crn:7: somebody else", || drop(one.given(LINE))));
        assert_eq!(other.given(LINE).rows, [1, 2]);
    });
}

/// A pointer that gives the way it was made with, as anybody may write one.
struct Kept<'a, T>(&'a Whole<T>, Trail<'a>);

impl<T> At<T> for Kept<'_, T> {
    fn borrow(&self) -> Looking<'_, T> {
        self.0.borrow()
    }

    fn borrow_mut(&self) -> Changing<'_, T> {
        self.0.borrow_mut()
    }

    fn trail(&self) -> Option<Trail<'_>> {
        Some(self.1)
    }
}

#[test]
fn a_way_that_somebody_kept_asks_at_each_look() {
    attached(|py| {
        let list = whole(vec![1, 2]);
        let kept = Kept(&list, list.trail().unwrap());
        let name = Item::new(&kept, 0, LINE);

        while_detached(py, || {
            assert_eq!(format!("{:?}", kept.1), "Trail { here: None, .. }");
            assert!(stops("not attached", || drop(name.clone())));
            assert!(stops("not attached", || drop(moving::anything(&kept, LINE))));
            drop(name);
        });
        assert!(is_held(&list), "the name stays known");
    });
}
