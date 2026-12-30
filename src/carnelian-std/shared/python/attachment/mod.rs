//! Whether this thread is attached to the interpreter that owns the objects, and the proof of it.

mod symbols;

use std::ffi::c_void;
use std::marker::PhantomData;
use std::mem::transmute;
use std::ptr::null_mut;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize};

use pyo3::exceptions::PyImportError;
use pyo3::{ffi, PyResult, Python};

use symbols::Library;

/// A Python without a GIL has more than the count and the type at the head of an object.
const _: () = assert!(
    size_of::<ffi::PyObject>() == 2 * size_of::<usize>(),
    "a shared object needs a Python with a GIL"
);

static MAIN: AtomicUsize = AtomicUsize::new(0);
static IS_OLD: AtomicBool = AtomicBool::new(false);
static CURRENT: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

/// Gives the current thread state of CPython, or null.
type Current = unsafe extern "C" fn() -> *mut ffi::PyThreadState;
/// Gives the main interpreter.
type Main = unsafe extern "C" fn() -> *mut ffi::PyInterpreterState;

#[cfg(test)]
thread_local! {
    static CHECKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How often this thread has asked, without the debug assertions.
#[cfg(test)]
pub(super) fn checks() -> usize {
    CHECKS.get()
}

/// Makes the main interpreter, which has to be that of `py`, the owner of all shared objects.
///
/// Its address stands for it. No other interpreter gets that one, as it is part of the process.
pub fn own(py: Python<'_>) -> PyResult<()> {
    if Python::version_str().contains("free-threading") {
        return Err(PyImportError::new_err("this module needs a Python with a GIL"));
    }

    let library = Library::linked()?;
    let main = library.function(&[c"PyInterpreterState_Main"])?;
    let current =
        library.function(&[c"PyThreadState_GetUnchecked", c"_PyThreadState_UncheckedGet"])?;

    // SAFETY: CPython has this function, with this type, since 3.10.
    let main = unsafe { transmute::<*const c_void, Main>(main)() };
    if unsafe { ffi::PyInterpreterState_Get() } != main {
        return Err(PyImportError::new_err("this module works in the main interpreter only"));
    }

    IS_OLD.store(py.version_info() < (3, 12), Relaxed);
    MAIN.store(main as usize, Relaxed);
    CURRENT.store(current.cast_mut(), Release);
    Ok(())
}

/// Asks CPython whether this thread is attached to the owner.
#[inline(always)]
fn ask() -> bool {
    let current = CURRENT.load(Acquire);
    if current.is_null() {
        return false;
    }
    // SAFETY: `own` has put the function there.
    let state = unsafe { transmute::<*mut c_void, Current>(current)() };
    if state.is_null() {
        return false;
    }

    // Before 3.12 the current state is that of the process, not that of this thread.
    if IS_OLD.load(Relaxed) && state != unsafe { ffi::PyGILState_GetThisThreadState() } {
        return false;
    }
    MAIN.load(Relaxed) == unsafe { ffi::PyThreadState_GetInterpreter(state) } as usize
}

/// The check of the public operations and of `enter`.
#[inline(always)]
pub(crate) fn is_attached() -> bool {
    #[cfg(test)]
    CHECKS.set(CHECKS.get() + 1);
    ask()
}

/// Stops when the thread is not attached.
#[inline(always)]
pub(crate) fn require() {
    assert!(
        is_attached(),
        "a shared object was used on a thread that is not attached to its Python"
    );
}

/// Proof that the thread is attached for as long as a reference to it can be used.
#[doc(hidden)]
pub struct Attached<'a>(PhantomData<(&'a (), *mut ())>);

impl Attached<'_> {
    /// Checks once and runs `body` with the proof. It stops if the thread is not attached.
    ///
    /// # Safety
    /// `body` is written by Carnelian. It gives no other code the proof or anything made with it,
    /// not even by reference and not in a closure, except a `&Shared` and what `into_handle` gives.
    #[inline(always)]
    pub unsafe fn enter<R>(body: impl for<'a> FnOnce(&Attached<'a>) -> R) -> R {
        require();
        body(&Attached(PhantomData))
    }

    /// Confirms the proof in debug builds.
    #[inline(always)]
    pub(super) fn confirm(&self) {
        debug_assert!(ask(), "used the proof of an entry while detached");
    }
}
