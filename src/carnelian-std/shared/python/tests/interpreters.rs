//! Only the main interpreter has shared objects.

use pyo3::ffi;

use crate::shared::python::attachment::is_attached;
use crate::shared::python::tests::{attached, child, is_child, stops};
use crate::shared::python::{own, shared, HandleExt};

/// Runs `test` on a new thread, attached to this interpreter.
unsafe fn in_interpreter<R>(interpreter: usize, test: impl FnOnce() -> R) -> R {
    unsafe {
        let state = ffi::PyThreadState_New(interpreter as *mut ffi::PyInterpreterState);
        ffi::PyEval_RestoreThread(state);
        let seen = test();
        ffi::PyThreadState_Clear(state);
        ffi::PyThreadState_Delete(ffi::PyEval_SaveThread());
        seen
    }
}

#[test]
fn only_the_main_interpreter_can_own() {
    if !is_child() {
        let output =
            child("shared::python::tests::interpreters::only_the_main_interpreter_can_own");
        assert!(output.status.success(), "{output:?}");
        return;
    }

    pyo3::Python::initialize();
    pyo3::Python::attach(|py| {
        let object = shared(1);
        // Interpreters come and go, and may get the same address again. None of them owns anything.
        for _ in 0..3 {
            // SAFETY: the old state comes back before anything else uses Python.
            unsafe {
                let mine = ffi::PyThreadState_Get();
                let other = ffi::Py_NewInterpreter();
                assert!(!other.is_null());

                assert!(own(py).is_err());
                ffi::PyErr_Clear();
                assert!(!is_attached());

                ffi::Py_EndInterpreter(other);
                ffi::PyThreadState_Swap(mine);
            }
            assert!(!is_attached(), "nobody owns the objects yet");
        }

        own(py).unwrap();
        assert_eq!(*object.borrow(), 1);
    });
}

#[test]
fn another_interpreter_is_refused() {
    if !is_child() {
        let output = child("shared::python::tests::interpreters::another_interpreter_is_refused");
        assert!(output.status.success(), "{output:?}");
        return;
    }

    attached(|py| {
        let object = shared(1);
        // SAFETY: the old state comes back before anything else uses Python.
        unsafe {
            let mine = ffi::PyThreadState_Get();
            let other = ffi::Py_NewInterpreter();
            assert!(!other.is_null() && ffi::PyThreadState_Get() == other);

            assert!(!is_attached());
            assert!(stops("not attached", || drop(object.clone())));

            // A thread that knows no other interpreter than this one.
            let interpreter = ffi::PyThreadState_GetInterpreter(other) as usize;
            ffi::PyThreadState_Swap(mine);
            let seen = py.detach(|| {
                std::thread::scope(|scope| {
                    scope.spawn(|| in_interpreter(interpreter, is_attached)).join().unwrap()
                })
            });
            assert!(!seen);

            ffi::PyThreadState_Swap(other);
            ffi::Py_EndInterpreter(other);
            ffi::PyThreadState_Swap(mine);
        }
        assert!(is_attached());
        assert_eq!(object.count(), 1);
    });
}
