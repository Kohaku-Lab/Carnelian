//! The entry: who gets in, how often anyone asks, and what holds inside.

mod detaching;
mod leaving;
mod smuggling;

use crate::shared::python::attachment::{checks, is_attached};
use crate::shared::python::tests::player::{self, team};
use crate::shared::python::tests::{attached, enter, stops};
use crate::shared::python::{shared, HandleExt};

#[test]
fn a_function_checks_once_however_long_it_runs() {
    attached(|_| {
        for size in [1, 10, 1000] {
            let team = team(size);

            let before = checks();
            player::rescue(&team, 3);
            assert_eq!(checks() - before, 1, "{size} players");
        }
    });
}

#[test]
fn a_result_is_the_same_object() {
    attached(|_| {
        let team = team(4);
        let weakest = player::weakest(&team);

        assert_eq!(weakest.count(), 2);
        player::heal(&weakest, 10);
        assert_eq!(team.borrow()[3].borrow().hp, 11);
    });
}

#[test]
fn a_thread_that_never_attached_is_refused_while_another_is_attached() {
    attached(|_| {
        let object = shared(1);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                assert!(!is_attached());
                assert!(stops("not attached", || enter(|_| ())));
                assert!(stops("not attached", || drop(object.clone())));
            });
        });
        assert_eq!(object.count(), 1);
    });
}

#[test]
fn a_detached_thread_is_refused_and_enters_again_later() {
    attached(|py| {
        let object = shared(1);

        py.detach(|| assert!(stops("not attached", || enter(|at| drop(object.clone_in(at))))));

        enter(|at| assert_eq!(*object.borrow_in(at), 1));
        assert_eq!(object.count(), 1);
    });
}

#[test]
fn an_entry_inside_of_an_entry_ends_first() {
    attached(|_| {
        let object = shared(1);
        enter(|outer| {
            let held = object.clone_in(outer);
            enter(|inner| assert_eq!(held.clone_in(inner).count(), 3));
            assert_eq!(held.count(), 2);
        });
    });
}
