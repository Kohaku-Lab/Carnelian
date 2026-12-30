//! Values that are made once, when somebody first asks, for all threads of Python.

use std::sync::OnceLock;

use pyo3::sync::OnceLockExt;
use pyo3::Python;

use super::attachment::require;

/// A value of the whole file that can have pointers in it. Everybody gets the same one.
pub struct Constant<T> {
    made: OnceLock<T>,
    make: fn() -> T,
}

impl<T> Constant<T> {
    /// A value that `make` gives when it is first needed.
    pub const fn new(make: fn() -> T) -> Self {
        Self { made: OnceLock::new(), make }
    }

    /// The value. A thread that has to wait for another one lets go of the GIL meanwhile.
    #[inline]
    pub fn get(&self) -> &T {
        self.made.get().unwrap_or_else(|| self.first())
    }

    /// Makes the value, or waits until it is made.
    #[cold]
    fn first(&self) -> &T {
        require();
        // SAFETY: the line above.
        let py = unsafe { Python::assume_attached() };
        self.made.get_or_init_py_attached(py, self.make)
    }
}
