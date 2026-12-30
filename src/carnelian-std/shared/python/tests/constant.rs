//! Values that are made once for all threads.

use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::Barrier;
use std::time::Duration;
use std::{process, thread};

use pyo3::Python;

use super::{attached, child, is_child, stops};
use crate::shared::python::{new, Constant, HandleExt, List};

#[test]
fn every_thread_has_the_same_one() {
    static HITS: Constant<List<i64>> = Constant::new(|| new(vec![1]));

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
        new(vec![1])
    });

    if !is_child() {
        let output = child(
            "shared::python::tests::constant::\
             two_threads_that_need_it_first_do_not_wait_for_each_other",
        );
        assert!(output.status.success(), "{output:?}");
        return;
    }

    // A process that waits for ever is ended.
    thread::spawn(|| {
        thread::sleep(Duration::from_secs(20));
        process::abort();
    });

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
        new(vec![1])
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
        new(vec![1])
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
