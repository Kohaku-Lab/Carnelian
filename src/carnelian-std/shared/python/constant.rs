//! Values that are made once, when somebody first asks, for all threads of Python.

use std::cell::RefCell;
use std::ptr::from_ref;
use std::sync::OnceLock;

use pyo3::sync::OnceLockExt;
use pyo3::Python;

use super::attachment::is_attached;
use super::pointer::Unusable;

thread_local! {
    /// Where the constants are that this thread makes now, or waits for.
    static ASKED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

/// A value of the whole file that can have pointers in it. Everybody gets the same one.
pub struct Constant<T> {
    made: OnceLock<T>,
    make: fn() -> T,
}

/// Takes the last one off again, also when making it stopped.
struct Done;

impl Drop for Done {
    fn drop(&mut self) {
        ASKED.with_borrow_mut(|all| all.pop());
    }
}

impl<T> Constant<T> {
    /// A value that `make` gives when it is first needed.
    pub const fn new(make: fn() -> T) -> Self {
        Self { made: OnceLock::new(), make }
    }

    /// The value. A thread that has to wait for another one lets go of the GIL meanwhile.
    #[inline]
    pub fn get(&self) -> &T {
        self.try_get().unwrap_or_else(|why| panic!("this value cannot be made here: {why:?}"))
    }

    /// Lets `look` have the value, as one of a single thread does.
    #[inline]
    pub fn with<R>(&self, look: impl FnOnce(&T) -> R) -> R {
        look(self.get())
    }

    /// The value, or why it cannot be made here.
    #[inline]
    pub fn try_get(&self) -> Result<&T, Unusable> {
        self.made.get().map_or_else(|| self.first(), Ok)
    }

    /// Makes the value, or waits until it is made.
    ///
    /// PyO3 decides whether this thread may let go of the GIL. While Python collects garbage it may not,
    /// although it is attached. It can run code of Python before the value is begun, which may ask again.
    #[cold]
    fn first(&self) -> Result<&T, Unusable> {
        let here = from_ref(self).addr();
        if ASKED.with_borrow(|all| all.contains(&here)) {
            return Err(Unusable::Borrowed);
        }
        if !is_attached() {
            return Err(Unusable::Detached);
        }

        ASKED.with_borrow_mut(|all| all.push(here));
        let _done = Done;
        Python::try_attach(|py| self.made.get_or_init_py_attached(py, self.make))
            .ok_or(Unusable::Detached)
    }
}
