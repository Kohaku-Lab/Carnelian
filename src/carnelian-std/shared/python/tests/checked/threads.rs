//! Threads that use the same objects at the same time.

use std::cell::RefCell;

use crate::shared::python::tests::player::{self, Player, Team};
use crate::shared::python::tests::{attached, enter};
use crate::shared::python::{shared, HandleExt, Shared};

use pyo3::prelude::*;

/// How many threads take turns.
const THREADS: i64 = 4;
/// How often each does.
const ROUNDS: i64 = 2000;

/// Takes what every thread may use.
fn for_all_threads<T: Send + Sync>(_: &T) {}

/// Lets go of the GIL three times: twice in the function, and at the end.
fn one_round(team: &Team, index: usize) {
    Python::attach(|py| {
        enter(|at| {
            let player = team.borrow_in(at)[index].clone_in(at);
            py.detach(std::thread::yield_now);

            let second = player.clone_in(at);
            py.detach(std::thread::yield_now);
            second.borrow_mut_in(at).hp += 1;
        });
        player::heal(&team.borrow()[0], 1);
    });
}

#[test]
fn counts_and_values_are_exact_after_threads_took_turns() {
    attached(|py| {
        let made = |hp| shared(Player { hp });
        let team: Team = shared((0..10).map(|_| made(0)).collect());

        let work = || (0..ROUNDS).for_each(|at| one_round(&team, at as usize % 10));
        py.detach(|| {
            std::thread::scope(|scope| {
                for _ in 0..THREADS {
                    scope.spawn(work);
                }
            })
        });

        let team = team.borrow();
        assert_eq!(team.iter().map(|player| player.borrow().hp).sum::<i64>(), THREADS * ROUNDS * 2);
        assert!(team.iter().all(|player| player.count() == 1));
    });
}

#[test]
fn an_object_that_holds_its_own_class_is_for_all_threads() {
    /// A list that is linked.
    struct Node {
        next: Option<Shared<Node>>,
    }

    attached(|_| {
        let node = shared(Node { next: Some(shared(Node { next: None })) });
        for_all_threads(&node);
        assert!(node.borrow().next.as_ref().unwrap().borrow().next.is_none());
    });
}

#[test]
fn what_a_thread_keeps_until_its_end_is_not_let_go() {
    thread_local! {
        static KEPT: RefCell<Option<Shared<i32>>> = const { RefCell::new(None) };
    }

    attached(|py| {
        let object = shared(1);
        py.detach(|| {
            std::thread::scope(|scope| {
                let keep = || Python::attach(|_| KEPT.set(Some(object.clone())));
                scope.spawn(keep).join().unwrap();
            })
        });
        assert_eq!(object.count(), 2);
    });
}
