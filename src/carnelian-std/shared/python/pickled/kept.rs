//! What stands for one thing while `pickle` has it.

use std::any::Any;
use std::sync::OnceLock;

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::PyTuple;

use super::Leaving;

/// A value of Rust, whatever its type.
pub(super) type Value = Box<dyn Any + Send + Sync>;

/// What reads the parts of a thing.
type Reads = Box<dyn Fn(&Leaving<'_>) -> PyResult<Py<PyTuple>> + Send + Sync>;

/// One thing that several others may lead to.
#[pyclass(frozen, weakref, name = "Kept", module = "carnelian")]
pub struct Kept(pub(super) Way);

/// Where it goes.
pub(super) enum Way {
    /// To `pickle`.
    Out {
        /// Reads what is in it.
        parts: Reads,
        /// What makes it again.
        back: Py<PyAny>,
        /// What led to it first.
        above: Option<Py<Kept>>,
    },
    /// Back to Rust.
    In {
        /// What is in it, for the first one that says its type.
        raw: Option<Py<PyAny>>,
        made: OnceLock<Value>,
    },
}

#[pymethods]
impl Kept {
    /// What makes it again, and from what.
    fn __reduce__(slf: &Bound<'_, Self>) -> PyResult<(Py<PyAny>, Py<PyTuple>)> {
        let Way::Out { parts, back, .. } = &slf.get().0 else {
            return Err(PyTypeError::new_err("only what Carnelian pickles holds one of these"));
        };
        let py = slf.py();
        let from = Leaving::from_thing(back.bind(py).clone(), slf.clone());
        Ok((back.clone_ref(py), parts(&from)?))
    }
}
