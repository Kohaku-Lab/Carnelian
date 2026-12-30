//! Values that are made once for all threads.

use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::{Barrier, Mutex};
use std::time::Duration;
use std::{process, thread};

use pyo3::prelude::*;
use pyo3::types::{PyCFunction, PyDict};

use super::{attached, child, is_child, stops};
use crate::shared::python::{shared, Constant, HandleExt, List, Unusable};

#[test]
fn every_thread_has_the_same_one() {
    static HITS: Constant<List<i64>> = Constant::new(|| shared(vec![1]));

    attached(|py| {
        HITS.get().borrow_mut().push(2);
        py.detach(|| {
            let other = || Python::attach(|_| HITS.get().borrow_mut().push(3));
            thread::scope(|scope| scope.spawn(other).join().unwrap());
        });
        assert_eq!(*HITS.get().borrow(), [1, 2, 3]);
        assert_eq!(HITS.get().count(), 1);
    });
}

/// Ends the process of a test that waits for ever.
fn end_later() {
    thread::spawn(|| {
        thread::sleep(Duration::from_secs(20));
        process::abort();
    });
}

/// Both threads need the value, and the one that makes it lets go of the GIL meanwhile.
#[test]
fn two_threads_that_need_it_first_do_not_wait_for_each_other() {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    static BEGUN: Barrier = Barrier::new(2);
    static HITS: Constant<List<i64>> = Constant::new(|| {
        MADE.fetch_add(1, SeqCst);

        // The other thread gets the GIL and asks, while this one is in the middle.
        Python::attach(|py| {
            py.detach(|| {
                BEGUN.wait();
                thread::sleep(Duration::from_millis(200));
            })
        });
        shared(vec![1])
    });

    if !is_child() {
        let output = child(
            "shared::python::tests::constant::\
             two_threads_that_need_it_first_do_not_wait_for_each_other",
        );
        assert!(output.status.success(), "{output:?}");
        return;
    }

    end_later();
    attached(|py| {
        py.detach(|| {
            thread::scope(|scope| {
                scope.spawn(|| Python::attach(|_| HITS.get().borrow_mut().push(2)));
                BEGUN.wait();
                Python::attach(|_| HITS.get().borrow_mut().push(2));
            })
        });

        assert_eq!(*HITS.get().borrow(), [1, 2, 2]);
        assert_eq!(MADE.load(SeqCst), 1);
    });
}

#[test]
fn one_that_could_not_be_made_is_made_later() {
    static TRIES: AtomicUsize = AtomicUsize::new(0);
    static HITS: Constant<List<i64>> = Constant::new(|| {
        assert!(TRIES.fetch_add(1, SeqCst) > 0, "not yet");
        shared(vec![1])
    });

    attached(|_| {
        assert!(stops("not yet", || drop(HITS.get().clone())));
        assert_eq!(*HITS.get().borrow(), [1]);
    });
}

#[test]
fn a_detached_thread_does_not_make_it() {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    static HITS: Constant<List<i64>> = Constant::new(|| {
        MADE.fetch_add(1, SeqCst);
        shared(vec![1])
    });

    attached(|py| {
        let ask = || drop(HITS.get().clone());
        py.detach(|| assert!(stops("cannot be made here: Detached", ask)));
        assert_eq!(MADE.load(SeqCst), 0);

        ask();
        py.detach(|| assert!(stops("not attached", ask)));
    });
}

#[test]
fn one_that_needs_itself_stops() {
    static HITS: Constant<List<i64>> = Constant::new(|| HITS.get().clone());

    attached(|_| {
        assert!(stops("cannot be made here: Borrowed", || drop(HITS.get().clone())));
        assert!(stops("cannot be made here: Borrowed", || drop(HITS.get().clone())));
    });
}

/// PyO3 lets go of what other threads dropped before it begins the value, and that runs code of Python.
#[test]
fn one_that_is_asked_for_before_it_begins_stops() {
    static SEEN: Mutex<Vec<Option<Unusable>>> = Mutex::new(Vec::new());
    static HITS: Constant<List<i64>> = Constant::new(|| shared(vec![1]));

    if !is_child() {
        let output =
            child("shared::python::tests::constant::one_that_is_asked_for_before_it_begins_stops");
        assert!(output.status.success(), "{output:?}");
        return;
    }

    end_later();
    attached(|py| {
        let ask = PyCFunction::new_closure(py, None, None, |_, _| {
            SEEN.lock().unwrap().push(HITS.try_get().err());
        });
        let names = PyDict::new(py);
        names.set_item("ask", ask.unwrap()).unwrap();
        py.run(c"class Last:\n    __del__ = lambda _, ask=ask: ask()", Some(&names), None).unwrap();

        let last = names.get_item("Last").unwrap().unwrap().call0().unwrap().unbind();
        thread::scope(|scope| scope.spawn(|| drop(last)).join().unwrap());

        assert_eq!(*HITS.get().borrow(), [1]);
        assert_eq!(*SEEN.lock().unwrap(), [Some(Unusable::Borrowed)]);
    });
}
