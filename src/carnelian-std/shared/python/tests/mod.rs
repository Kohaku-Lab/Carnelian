//! What has to hold for one check where a function begins to be enough.
//!
//! Debug builds confirm the proof at each use.

mod checked;
mod constant;
mod entered;
mod interpreters;
#[cfg(feature = "own")]
mod parts;
mod player;
mod values;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::process::{Command, Output};
use std::sync::Once;

use pyo3::{ffi, Python};

use super::{own, Attached};

static START: Once = Once::new();

/// Runs a test attached to the interpreter that owns the objects.
fn attached<R>(test: impl FnOnce(Python<'_>) -> R) -> R {
    START.call_once(Python::initialize);
    Python::attach(|py| {
        own(py).unwrap();
        test(py)
    })
}

/// Enters as a function of Carnelian does.
fn enter<R>(body: impl for<'a> FnOnce(&Attached<'a>) -> R) -> R {
    // SAFETY: the tests give the proof only to code of their own.
    unsafe { Attached::enter(body) }
}

/// Whether the code stops, and with these words.
fn stops(with: &str, code: impl FnOnce()) -> bool {
    let Err(error) = catch_unwind(AssertUnwindSafe(code)) else { return false };
    let text = error
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| error.downcast_ref::<&str>().copied())
        .unwrap_or_default();
    assert!(text.contains(with), "stopped with {text:?}");
    true
}

/// Lets another thread run `work` attached while this one is detached, as a crate or Python may do.
fn hand_over(work: impl FnOnce() + Send) {
    Python::attach(|py| {
        py.detach(|| {
            std::thread::scope(|scope| {
                scope.spawn(|| Python::attach(|_| work())).join().unwrap();
            })
        })
    });
}

/// Runs `work` detached on this thread, also when it has what `Python::detach` does not take.
fn while_detached<R>(_: Python<'_>, work: impl FnOnce() -> R) -> R {
    /// Attaches again.
    struct Back(*mut ffi::PyThreadState);
    impl Drop for Back {
        fn drop(&mut self) {
            unsafe { ffi::PyEval_RestoreThread(self.0) }
        }
    }

    // SAFETY: the state is that of this thread, and comes back before anybody uses Python here.
    let _back = Back(unsafe { ffi::PyEval_SaveThread() });
    work()
}

/// Whether this is the process that `child` started.
fn is_child() -> bool {
    std::env::var_os("CARNELIAN_STD_CHILD").is_some()
}

/// Runs one test in a process of its own.
fn child(name: &str) -> Output {
    Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env("CARNELIAN_STD_CHILD", "1")
        .output()
        .unwrap()
}
