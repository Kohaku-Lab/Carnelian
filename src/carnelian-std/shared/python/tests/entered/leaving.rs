//! Every way out of a function lets go of the same things, in the same order.

use std::cell::RefCell;

use crate::shared::python::attachment::is_attached;
use crate::shared::python::tests::{attached, enter, stops};
use crate::shared::python::{new_in, shared, Attached, HandleExt, Shared};

thread_local! {
    static SEEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Writes down that it is dropped, and whether `other` is free to be changed by then.
struct Noted(&'static str, Option<Shared<i64>>);

impl Drop for Noted {
    fn drop(&mut self) {
        assert!(is_attached());
        if let Some(other) = &self.1 {
            *other.borrow_mut() += 1;
        }
        SEEN.with_borrow_mut(|seen| seen.push(self.0.to_string()));
    }
}

/// How the function is left.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    End,
    Return,
    Error,
    Break,
    Panic,
}

/// Holds two objects and a borrow, and leaves.
fn body(at: &Attached<'_>, way: Way, object: &Shared<i64>) -> Result<i64, String> {
    let _first = new_in(at, Noted("first", Some(object.clone())));
    let _second = new_in(at, Noted("second", None));

    #[allow(clippy::never_loop)]
    loop {
        let _inner = new_in(at, Noted("inner", None));
        let held = object.clone_in(at);
        let mut writing = held.borrow_mut_in(at);
        *writing += 10;

        match way {
            Way::End => {}
            Way::Return => return Ok(1),
            Way::Error => Err("failed")?,
            Way::Break => break,
            Way::Panic => panic!("on purpose"),
        }

        drop(writing);
        break;
    }
    Ok(0)
}

#[test]
fn every_way_out_lets_go_in_order() {
    attached(|_| {
        for way in [Way::End, Way::Return, Way::Error, Way::Break, Way::Panic] {
            let object = shared(0);
            SEEN.take();

            let run = || drop(enter(|at| body(at, way, &object)));
            if way == Way::Panic {
                assert!(stops("on purpose", run));
            } else {
                run();
            }

            assert_eq!(SEEN.take(), ["inner", "second", "first"], "{way:?}");
            assert_eq!((*object.borrow_mut(), object.count()), (11, 1), "{way:?}");
        }
    });
}

#[test]
fn a_drop_that_panics_leaves_the_others_right() {
    /// Panics when it is dropped.
    struct Bad;
    impl Drop for Bad {
        fn drop(&mut self) {
            panic!("in drop");
        }
    }

    attached(|_| {
        let object = shared(0);
        assert!(stops("in drop", || {
            enter(|at| {
                let held = object.clone_in(at);
                let _writing = held.borrow_mut_in(at);
                let _bad = new_in(at, Bad);
            })
        }));
        assert_eq!((*object.borrow_mut(), object.count()), (0, 1));
    });
}

#[test]
fn a_name_that_leaves_is_counted_once() {
    attached(|_| {
        let object = shared(0);
        let out = enter(|at| object.clone_in(at).into_handle());
        assert_eq!(object.count(), 2);
        drop(out);
        assert_eq!(object.count(), 1);
    });
}
