//! Public borrows that leave the scope in which the thread was attached.

use pyo3::Python;

use crate::shared::python::attachment::is_attached;
use crate::shared::python::tests::{attached, stops, while_detached};
use crate::shared::python::{shared, Shared};

/// Runs `test` with an object, on a thread that is not attached.
fn beside(test: impl FnOnce(&Shared<i64>) + Send) {
    attached(|py| {
        py.detach(|| {
            std::thread::scope(|scope| {
                scope.spawn(|| test(&shared(42))).join().unwrap();
            })
        })
    });
}

#[test]
fn a_reading_that_leaves_can_be_read_and_keeps_writers_out_for_ever() {
    beside(|object| {
        let reading = Python::attach(|_| object.borrow());
        assert!(!is_attached());

        // Another thread is attached now, and may only read.
        std::thread::scope(|scope| {
            let other = || {
                Python::attach(|_| {
                    assert_eq!(*object.borrow(), 42);
                    assert!(stops("still borrowed", || *object.borrow_mut() += 1));
                })
            };
            scope.spawn(other).join().unwrap();
        });
        assert_eq!(*reading, 42);
        drop(reading);

        Python::attach(|_| {
            assert_eq!(*object.borrow(), 42);
            assert!(stops("by code that let go of the GIL", || *object.borrow_mut() += 1));
        });
    });
}

#[test]
fn a_writing_that_leaves_keeps_everybody_out_for_ever() {
    beside(|object| {
        let mut writing = Python::attach(|_| object.borrow_mut());
        *writing += 1;
        assert_eq!(*writing, 43);
        drop(writing);

        Python::attach(|_| {
            assert!(stops("still being changed", || drop(object.borrow())));
            assert!(stops("still borrowed", || *object.borrow_mut() += 1));
        });
    });
}

#[test]
fn a_reading_that_comes_back_ends_as_always() {
    beside(|object| {
        let reading = Python::attach(|_| object.borrow());
        Python::attach(|_| {
            drop(reading);
            *object.borrow_mut() += 1;
            assert_eq!(*object.borrow(), 43);
        });
    });
}

#[test]
fn an_object_left_borrowed_is_freed_with_its_last_name() {
    /// Tells when it is freed.
    struct Freed(std::sync::mpsc::Sender<()>);
    impl Drop for Freed {
        fn drop(&mut self) {
            self.0.send(()).unwrap();
        }
    }

    let (freed, told) = std::sync::mpsc::channel();
    attached(|py| {
        let object = shared(Freed(freed));
        let reading = object.borrow();
        while_detached(py, || drop(reading));
        drop(object);
    });
    told.try_recv().unwrap();
}
