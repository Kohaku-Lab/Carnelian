//! What stands for one thing while `pickle` has it.

use std::any::Any;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple};

use super::{Again, Leaving};

/// A value of Rust, whatever its type.
pub(super) type Value = Box<dyn Any + Send + Sync>;

/// What reads the parts of a thing.
pub(super) type Reads = Box<dyn Fn(&Leaving<'_>) -> PyResult<Py<PyAny>> + Send + Sync>;

/// One thing that several others may lead to.
#[pyclass(frozen, weakref, name = "Kept", module = "carnelian")]
pub struct Kept(pub(super) Way);

/// Where it goes.
pub(super) enum Way {
    /// To `pickle`.
    Out {
        /// Which step makes it again.
        step: &'static str,
        /// Reads what is in it.
        parts: Reads,
        /// What makes it again.
        back: Py<PyAny>,
        /// Whether somebody asked for the parts before.
        was_asked: AtomicBool,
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
    fn __reduce__(slf: &Bound<'_, Self>) -> PyResult<Again> {
        let Way::Out { step, back, was_asked, .. } = &slf.get().0 else {
            return Err(PyTypeError::new_err("only what Carnelian pickles holds one of these"));
        };

        // A pickler asks once for what it is done with. Who asks again is in a circle, or is another one.
        if was_asked.swap(true, Ordering::Relaxed) && leads_back(slf)? {
            let message = "this leads back to itself, which cannot be pickled";
            return Err(PyValueError::new_err(message));
        }
        Ok((back.clone_ref(slf.py()), (*step, slf.get().parts(slf.py())?)))
    }
}

impl Kept {
    /// What is in it now.
    fn parts(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match &self.0 {
            Way::Out { parts, back, .. } => parts(&Leaving::from_thing(back.bind(py).clone())),
            Way::In { .. } => Ok(py.None()),
        }
    }
}

/// Whether a thing can be reached from what is in it.
fn leads_back(from: &Bound<'_, Kept>) -> PyResult<bool> {
    let py = from.py();

    // All that was met stays here, so that no two of them have one address.
    let mut met = vec![from.clone()];
    let mut known = HashSet::from([from.as_ptr().addr()]);
    let mut open = vec![from.get().parts(py)?.into_bound(py)];

    while let Some(one) = open.pop() {
        if let Ok(all) = one.cast::<PyTuple>() {
            open.extend(all.iter());
        } else if let Ok(all) = one.cast::<PyList>() {
            open.extend(all.iter());
        } else if let Ok(next) = one.cast::<Kept>() {
            if next.is(from) {
                return Ok(true);
            }

            if known.insert(next.as_ptr().addr()) {
                met.push(next.clone());
                open.push(next.get().parts(py)?.into_bound(py));
            }
        }
    }
    Ok(false)
}
