//! Code from outside that detaches in the middle of a function, and what can be used meanwhile.

use std::cell::Cell;

use crate::shared::python::attachment::is_attached;
use crate::shared::python::tests::{attached, enter, hand_over, stops};
use crate::shared::python::{new_in, shared, HandleExt, Shared};

use pyo3::prelude::*;

/// A type of a crate whose `Drop` and `==` let another thread use the object.
struct Outside<'o>(&'o Shared<i64>);

impl Drop for Outside<'_> {
    fn drop(&mut self) {
        hand_over(|| *self.0.borrow_mut() += 1);
    }
}

impl PartialEq for Outside<'_> {
    fn eq(&self, other: &Self) -> bool {
        hand_over(|| *self.0.borrow_mut() += 100);
        std::ptr::eq(self.0, other.0)
    }
}

#[test]
fn a_drop_from_outside_returns_attached() {
    attached(|_| {
        let object = shared(0);
        enter(|at| {
            let held = object.clone_in(at);
            drop(Outside(&object));

            assert!(is_attached());
            assert_eq!(*held.borrow_in(at), 1);
            *held.clone_in(at).borrow_mut_in(at) += 10;
        });
        assert_eq!((*object.borrow(), object.count()), (11, 1));
    });
}

#[test]
fn the_last_name_runs_a_drop_that_detaches() {
    attached(|_| {
        let object = shared(0);
        enter(|at| {
            let last = new_in(at, Outside(&object));
            drop(last);
            assert!(is_attached());
            assert_eq!(*object.borrow_in(at), 1);
        });
    });
}

#[test]
fn an_eq_from_outside_returns_attached() {
    attached(|_| {
        let object = shared(0);
        enter(|at| {
            let (left, right) = (Outside(&object), Outside(&object));
            assert!(left == right);

            assert!(is_attached());
            assert_eq!(*object.borrow_in(at), 100);
        });
        assert_eq!(*object.borrow(), 102);
    });
}

#[test]
fn a_borrow_of_the_function_keeps_writers_of_other_threads_out() {
    attached(|_| {
        let object = shared(5);
        enter(|at| {
            let reading = object.borrow_in(at);
            hand_over(|| {
                assert_eq!(*object.borrow(), 5);
                assert!(stops("still borrowed", || *object.borrow_mut() += 1));
                assert_eq!(object.clone().count(), 2);
            });
            assert_eq!(*reading, 5);
            drop(reading);

            let mut writing = object.borrow_mut_in(at);
            hand_over(|| assert!(stops("still being changed", || drop(object.borrow()))));
            *writing += 1;
        });
        assert_eq!((*object.borrow(), object.count()), (6, 1));
    });
}

#[test]
fn python_code_that_switches_threads_returns_attached() {
    attached(|py| {
        let object = shared(0);
        let sleep = py.import("time").unwrap().getattr("sleep").unwrap();
        enter(|at| {
            for _ in 0..20 {
                let held = object.clone_in(at);
                sleep.call1((0.0005,)).unwrap();
                *held.borrow_mut_in(at) += 1;
            }
        });
        assert_eq!((*object.borrow(), object.count()), (20, 1));
    });
}

#[test]
fn while_detached_only_the_checked_operations_are_there_and_they_stop() {
    attached(|py| {
        let object = shared(1);
        enter(|at| {
            let held = object.clone_in(at);
            let public: &Shared<i32> = &held;

            py.detach(|| {
                assert!(stops("not attached", || drop(public.clone())));
                assert!(stops("not attached", || drop(public.borrow())));
                assert!(stops("not attached", || drop(public.borrow_mut())));
            });
            assert_eq!(held.count(), 2);
        });
    });
}

#[test]
fn a_pointer_dropped_while_detached_stays_counted_and_is_never_freed() {
    /// Tells when it is freed.
    struct Freed<'c>(&'c Cell<bool>);
    // SAFETY: the test looks at the cell from one thread.
    unsafe impl Send for Freed<'_> {}
    unsafe impl Sync for Freed<'_> {}
    impl Drop for Freed<'_> {
        fn drop(&mut self) {
            self.0.set(true);
        }
    }

    attached(|py| {
        let freed = Cell::new(false);
        let object = shared(Freed(&freed));
        let second = object.clone();

        py.detach(move || drop(second));
        assert_eq!(object.count(), 2);

        py.detach(move || drop(object));
        assert!(!freed.get());
    });
}

#[test]
fn a_panic_while_detached_unwinds_through_the_function_attached() {
    attached(|py| {
        let object = shared(0);
        assert!(stops("from outside", || {
            enter(|at| {
                let held = object.clone_in(at);
                let _writing = held.borrow_mut_in(at);
                let _last = new_in(at, Attests);
                py.detach(|| panic!("from outside"));
            })
        }));
        assert_eq!((*object.borrow_mut(), object.count()), (0, 1));
    });

    /// Ends the process when it is dropped on a detached thread.
    struct Attests;
    impl Drop for Attests {
        fn drop(&mut self) {
            if !is_attached() {
                std::process::abort();
            }
        }
    }
}

#[test]
fn a_field_let_go_after_the_borrow_can_use_its_object() {
    /// Uses the object that it was in, when it is dropped.
    struct Back(Option<Shared<Option<Back>>>);
    impl Drop for Back {
        fn drop(&mut self) {
            if let Some(object) = self.0.take() {
                assert!(object.borrow().is_none());
            }
        }
    }

    attached(|_| {
        let object = shared(None);
        *object.borrow_mut() = Some(Back(Some(object.clone())));
        enter(|at| {
            let old = object.borrow_mut_in(at).take();
            drop(old);
        });
        assert_eq!(object.count(), 1);

        *object.borrow_mut() = Some(Back(Some(object.clone())));
        assert!(stops("still being changed", || enter(|at| *object.borrow_mut_in(at) = None)));
    });
}
