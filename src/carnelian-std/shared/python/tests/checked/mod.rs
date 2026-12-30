//! The public operations, each of which checks.

mod escaping;
mod suspending;
mod threads;

use crate::shared::python::attachment::checks;
use crate::shared::python::tests::player::team;
use crate::shared::python::tests::{attached, stops};
use crate::shared::python::{shared, HandleExt, Unusable};

#[test]
fn the_public_operations_check_every_time() {
    attached(|_| {
        let team = team(3);

        let before = checks();
        let first = team.borrow()[0].clone();
        assert_eq!(checks() - before, 3, "borrow, clone and the end of the borrow");
        drop(first);
        assert_eq!(checks() - before, 4);
    });
}

#[test]
fn a_caller_can_ask_first() {
    attached(|py| {
        let object = shared(1);
        let detached = py.detach(|| object.try_borrow().err());
        assert_eq!(detached, Some(Unusable::Detached));
        assert_eq!(py.detach(|| object.try_borrow_mut().err()), Some(Unusable::Detached));

        let reading = object.try_borrow().unwrap();
        assert_eq!(object.try_borrow_mut().err(), Some(Unusable::Borrowed));
        drop(reading);
        *object.try_borrow_mut().unwrap() += 1;
        assert_eq!(*object.borrow(), 2);
    });
}

#[test]
fn only_the_last_name_gives_the_value() {
    attached(|py| {
        let object = shared(vec![1]);
        let second = object.clone();
        assert_eq!(object.place(), second.place());

        let object = object.try_into_inside().err().unwrap();
        assert_eq!(object.count(), 2);
        drop(second);
        py.detach(|| assert!(stops("not attached", || assert!(object.count() > 0))));
        assert_eq!(object.try_into_inside().ok(), Some(vec![1]));

        let object = shared(vec![1]);
        py.detach(|| assert!(stops("not attached", || drop(object.try_into_inside()))));
    });
}

#[test]
fn an_object_can_be_made_detached() {
    attached(|py| {
        let object = py.detach(|| shared(7));
        assert_eq!((*object.borrow(), object.count()), (7, 1));
    });
}
