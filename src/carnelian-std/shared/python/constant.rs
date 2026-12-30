//! Values that are made once, when somebody first asks, for all threads of Python.

use std::ptr::from_ref;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::OnceLock;

use pyo3::sync::OnceLockExt;
use pyo3::Python;

use super::attachment::is_attached;
use super::pointer::Unusable;

thread_local! {
    /// Something of this thread, whose address stands for it.
    static HERE: u8 = const { 0 };
}

/// A value of the whole file that can have pointers in it. Everybody gets the same one.
pub struct Constant<T> {
    made: OnceLock<T>,
    make: fn() -> T,
    /// The thread that makes it now, or 0.
    maker: AtomicUsize,
}

/// Notes that nobody makes the value any more, also when that stopped.
struct Done<'a>(&'a AtomicUsize);

impl Drop for Done<'_> {
    fn drop(&mut self) {
        self.0.store(0, Relaxed);
    }
}

impl<T> Constant<T> {
    /// A value that `make` gives when it is first needed.
    pub const fn new(make: fn() -> T) -> Self {
        Self { made: OnceLock::new(), make, maker: AtomicUsize::new(0) }
    }

    /// The value. A thread that has to wait for another one lets go of the GIL meanwhile.
    #[inline]
    pub fn get(&self) -> &T {
        self.try_get().unwrap_or_else(|why| panic!("this value cannot be made here: {why:?}"))
    }

    /// The value, or why it cannot be made here.
    #[inline]
    pub fn try_get(&self) -> Result<&T, Unusable> {
        self.made.get().map_or_else(|| self.first(), Ok)
    }

    /// Makes the value, or waits until it is made.
    ///
    /// PyO3 decides whether this thread may let go of the GIL. While Python collects garbage it may not,
    /// although it is attached.
    #[cold]
    fn first(&self) -> Result<&T, Unusable> {
        let here = HERE.with(|here| from_ref(here).addr());
        // Only this thread writes its own address there, so it cannot see that by mistake.
        if self.maker.load(Relaxed) == here {
            return Err(Unusable::Borrowed);
        }
        if !is_attached() {
            return Err(Unusable::Detached);
        }

        let make = || {
            self.maker.store(here, Relaxed);
            let _done = Done(&self.maker);
            (self.make)()
        };
        Python::try_attach(|py| self.made.get_or_init_py_attached(py, make))
            .ok_or(Unusable::Detached)
    }
}
