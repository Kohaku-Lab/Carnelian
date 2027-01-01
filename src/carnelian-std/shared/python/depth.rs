//! How deep things may stand inside of each other, where a function calls itself for each level.

use std::cell::Cell;

use pyo3::exceptions::PyRecursionError;
use pyo3::{PyErr, PyResult};

/// As many as a program of Python has by itself. Each thread has the stack for it.
pub const DEEPEST: usize = 1000;

/// The error for what stands deeper than that.
pub fn too_deep() -> PyErr {
    let message = format!("more than {DEEPEST} values stand inside of each other");
    PyRecursionError::new_err(message)
}

/// Takes one step further inside, if there are not too many already.
pub fn inside<T>(step: impl FnOnce() -> PyResult<T>) -> PyResult<T> {
    thread_local!(static LEVEL: Cell<usize> = const { Cell::new(0) });

    /// Goes back when the step ends, in whatever way.
    struct Back(usize);

    impl Drop for Back {
        fn drop(&mut self) {
            LEVEL.set(self.0);
        }
    }

    let level = LEVEL.get();
    if level >= DEEPEST {
        return Err(too_deep());
    }

    let _back = Back(level);
    LEVEL.set(level + 1);
    step()
}
