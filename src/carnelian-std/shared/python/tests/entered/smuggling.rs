//! The one way into `py.detach` that types do not close: a wrapper that says `Send` and looks at the thread.

use std::ops::Deref;
use std::thread::{self, ThreadId};

use crate::shared::python::attachment::is_attached;
use crate::shared::python::tests::{attached, enter};
use crate::shared::python::Attached;

/// Does what the crate `send_wrapper` does: gives its value back on the thread that wrapped it.
struct SendWrapper<T>(T, ThreadId);

// SAFETY: this is the claim of the crate. It holds for threads, not for the GIL.
unsafe impl<T> Send for SendWrapper<T> {}

impl<T> SendWrapper<T> {
    /// Wraps a value on this thread.
    fn new(value: T) -> Self {
        Self(value, thread::current().id())
    }
}

impl<T> Deref for SendWrapper<T> {
    type Target = T;
    fn deref(&self) -> &T {
        assert_eq!(thread::current().id(), self.1);
        &self.0
    }
}

#[test]
fn a_send_wrapper_brings_the_proof_into_detach() {
    attached(|py| {
        enter(|at| {
            let wrapped = SendWrapper::new(at);
            let (inside, _) = py.detach(move || {
                let at: &Attached<'_> = &wrapped;
                (is_attached(), std::mem::size_of_val(at))
            });
            assert!(!inside, "the proof was there while the thread was detached");
        });
    });
}
