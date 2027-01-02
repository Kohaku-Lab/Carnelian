//! The ready route for exact scalar arguments. A miss goes to Python before any work starts.

use std::sync::atomic::{AtomicUsize, Ordering};

use pyo3::class::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple, PyType};

/// A function can keep its identity while its code or default values change.
type Definition = (Py<PyAny>, Py<PyAny>, Py<PyAny>);
/// A builtin must also stay unshadowed in the globals of the Python function.
type Binding = (Py<PyDict>, String, Py<PyAny>, bool);

/// One immutable entry, published only after the complete signature was checked.
#[pyclass(frozen, module = "carnelian._rs")]
pub struct Dispatch {
    types: Vec<Py<PyType>>,
    definitions: Vec<Definition>,
    bindings: Vec<Binding>,
    target: Py<PyAny>,
    calls: AtomicUsize,
}

impl Dispatch {
    /// Check the exact types without invoking Python's instance or equality protocols.
    fn matches(&self, args: &Bound<'_, PyTuple>) -> PyResult<bool> {
        if args.len() != self.types.len() {
            return Ok(false);
        }
        for (value, ty) in args.iter().zip(&self.types) {
            if !value.get_type().is(ty) {
                return Ok(false);
            }
        }

        let py = args.py();
        for (function, code, defaults) in &self.definitions {
            let f = function.bind(py);
            if !f.getattr(pyo3::intern!(py, "__code__"))?.is(code)
                || !f.getattr(pyo3::intern!(py, "__defaults__"))?.is(defaults)
                || !f.getattr(pyo3::intern!(py, "__kwdefaults__"))?.is_none()
            {
                return Ok(false);
            }
        }

        for (table, name, expected, absent) in &self.bindings {
            let current = table.bind(py).get_item(name)?;
            if current.is_none() != *absent || current.is_some_and(|one| !one.is(expected)) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

#[pymethods]
impl Dispatch {
    /// Keep the snapshot that was verified for this target, not a fresh lookup on publication.
    #[new]
    fn new(
        types: Vec<Py<PyType>>,
        definitions: Vec<Definition>,
        bindings: Vec<Binding>,
        target: Py<PyAny>,
    ) -> Self {
        Self { types, definitions, bindings, target, calls: AtomicUsize::new(0) }
    }

    /// A call either checks in full and runs once, or uses the general argument binder.
    fn __call__<'py>(
        &self,
        args: &Bound<'py, PyTuple>,
        entry: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = args.py();
        if !self.matches(args)? {
            return entry.call_method1("call", (args, PyDict::new(py)));
        }
        self.calls.fetch_add(1, Ordering::Relaxed);
        self.target.bind(py).call1(args)
    }

    /// Count calls that entered the target, including calls that raised.
    #[getter]
    fn calls(&self) -> usize {
        self.calls.load(Ordering::Relaxed)
    }

    /// The module namespace and the wrapper can both point back to this route.
    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.target)?;
        for ty in &self.types {
            visit.call(ty)?;
        }
        for (function, code, defaults) in &self.definitions {
            visit.call(function)?;
            visit.call(code)?;
            visit.call(defaults)?;
        }

        for (table, _, value, _) in &self.bindings {
            visit.call(table)?;
            visit.call(value)?;
        }
        Ok(())
    }
}
