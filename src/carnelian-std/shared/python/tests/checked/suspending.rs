//! `async` functions use the public operations: each step may run elsewhere, or detached.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

use crate::shared::python::tests::{attached, hand_over, stops, while_detached};
use crate::shared::python::{shared, HandleExt, Shared};

/// Waits for one step.
struct Once(bool);

impl Future for Once {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        if std::mem::replace(&mut self.0, true) {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }
}

/// Holds a name over an `await`, but no borrow.
async fn heal(object: Shared<i64>) -> i64 {
    let held = object.clone();
    *held.borrow_mut() += 1;
    Once(false).await;
    *held.borrow_mut() += 10;
    *object.borrow()
}

/// Holds a borrow over an `await`, which the compiler does not write.
async fn keeps_a_borrow(object: Shared<i64>) {
    let _reading = object.borrow();
    Once(false).await;
}

/// Does one step.
fn step<F: Future>(future: &mut Pin<Box<F>>) -> Poll<F::Output> {
    future.as_mut().poll(&mut Context::from_waker(Waker::noop()))
}

/// Takes what may go to another thread.
fn can_travel<T: Send>(value: T) -> T {
    value
}

#[test]
fn steps_can_run_on_different_threads() {
    attached(|_| {
        let object = shared(0);
        let mut future = can_travel(Box::pin(heal(object.clone())));
        assert_eq!(step(&mut future), Poll::Pending);
        assert_eq!(object.count(), 3);

        hand_over(|| assert_eq!(step(&mut future), Poll::Ready(11)));
        assert_eq!((*object.borrow(), object.count()), (11, 1));
    });
}

#[test]
fn a_step_while_detached_stops_and_changes_nothing() {
    attached(|py| {
        let object = shared(0);
        let mut future = Box::pin(heal(object.clone()));
        assert_eq!(step(&mut future), Poll::Pending);

        py.detach(|| assert!(stops("not attached", || assert!(step(&mut future).is_ready()))));
        assert_eq!(*object.borrow(), 1);
    });
}

#[test]
fn a_cancelled_function_lets_go_when_attached() {
    attached(|py| {
        let object = shared(0);
        let mut future = Box::pin(heal(object.clone()));
        assert_eq!(step(&mut future), Poll::Pending);
        drop(future);
        assert_eq!(object.count(), 1);

        let mut future = Box::pin(heal(object.clone()));
        assert_eq!(step(&mut future), Poll::Pending);
        py.detach(move || drop(future));
        assert_eq!(object.count(), 3, "it stays counted");
    });
}

#[test]
fn a_cancelled_borrow_ends_when_attached_and_stays_when_not() {
    attached(|py| {
        let object = shared(0);
        let mut future = Box::pin(keeps_a_borrow(object.clone()));
        assert_eq!(step(&mut future), Poll::Pending);
        drop(future);
        *object.borrow_mut() += 1;

        let mut future = Box::pin(keeps_a_borrow(object.clone()));
        assert_eq!(step(&mut future), Poll::Pending);
        while_detached(py, || drop(future));
        assert!(stops("still borrowed", || *object.borrow_mut() += 1));
        assert_eq!(*object.borrow(), 1);
    });
}
