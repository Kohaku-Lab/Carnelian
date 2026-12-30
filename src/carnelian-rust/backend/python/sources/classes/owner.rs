//! An exported object's handle is accessible only on the thread that created it.

mod owner {
    use std::mem::ManuallyDrop;
    use std::thread::{current, ThreadId};

    /// A handle that Python can carry, but not use, on another thread.
    pub(super) struct Local<T: 'static> {
        thread: ThreadId,
        value: ManuallyDrop<T>,
    }

    // SAFETY: Moving the wrapper never accesses T. Only its original thread can read or
    // drop T. A final reference released elsewhere leaks its handle without touching it.
    unsafe impl<T: 'static> Send for Local<T> {}
    // SAFETY: Only the owner's immutable, unique thread ID permits getting &T from Local.
    // T's own Send and Sync bounds govern what the owner can then pass to another thread.
    unsafe impl<T: 'static> Sync for Local<T> {}

    impl<T: 'static> Local<T> {
        /// Keeps a handle with the identity of the thread handing it over.
        pub(super) fn new(value: T) -> Self {
            Self { thread: current().id(), value: ManuallyDrop::new(value) }
        }

        /// The handle on its own thread, or a Python error everywhere else.
        pub(super) fn get(&self, class: &str) -> pyo3::PyResult<&T> {
            if self.thread != current().id() {
                let message = format!("this {class} belongs to the thread that made it; make it in this thread, or pass its values");
                return Err(pyo3::exceptions::PyRuntimeError::new_err(message));
            }
            Ok(&self.value)
        }
    }

    impl<T: 'static> Drop for Local<T> {
        fn drop(&mut self) {
            if self.thread == current().id() {
                // SAFETY: This destructor has exclusive access and runs once on the owner.
                unsafe { ManuallyDrop::drop(&mut self.value) }
            }
        }
    }
}
