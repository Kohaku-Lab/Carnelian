//! The way of a value back from `pickle`, which may have anything in it.

use std::sync::OnceLock;

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple};

use super::kept::{Kept, Value, Way};

/// What stands for an object that is made again.
pub fn object<T: Send + Sync + 'static>(py: Python<'_>, value: T) -> PyResult<Py<PyAny>> {
    let made = OnceLock::from(Box::new(value) as Value);
    Ok(Py::new(py, Kept(Way::In { raw: None, made }))?.into_any())
}

/// What stands for a collection, until something says the type of it.
pub fn collection(items: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    let one = Kept(Way::In { raw: Some(items.clone().unbind()), made: OnceLock::new() });
    Ok(Py::new(items.py(), one)?.into_any())
}

/// The value for which one stands. The first one that asks makes it.
pub fn back<T: Clone + Send + Sync + 'static>(
    given: &Bound<'_, PyAny>,
    make: impl FnOnce(&Bound<'_, PyAny>) -> PyResult<T>,
) -> PyResult<T> {
    let one = given.cast::<Kept>()?;
    let Way::In { raw, made } = &one.get().0 else { return Err(other()) };
    if let (None, Some(raw)) = (made.get(), raw) {
        let value = make(raw.bind(given.py()))?;
        // Nobody else makes it meanwhile, unless code of Python runs, and then the first one counts.
        let _ = made.set(Box::new(value));
    }
    made.get().and_then(|made| made.downcast_ref::<T>()).cloned().ok_or_else(other)
}

/// Another type than what reads it has.
pub fn known<T: Clone + Send + Sync + 'static>(given: &Bound<'_, PyAny>) -> PyResult<T> {
    back(given, |_| Err(other()))
}

/// The error for something that does not come from `pickle`, or not from this version of a program.
pub fn other() -> PyErr {
    PyTypeError::new_err("this was pickled as something else")
}

/// The parts, if there are as many.
pub fn sized<'a, 'py>(
    parts: &'a Bound<'py, PyTuple>,
    count: usize,
) -> PyResult<&'a Bound<'py, PyTuple>> {
    (parts.len() == count).then_some(parts).ok_or_else(other)
}

/// What `make` gives for the parts behind a text.
pub fn named<T>(
    given: &Bound<'_, PyAny>,
    make: impl FnOnce(&str, &Bound<'_, PyTuple>) -> PyResult<T>,
) -> PyResult<T> {
    let parts = given.cast::<PyTuple>()?;
    if parts.is_empty() {
        return Err(other());
    }
    let what: String = parts.get_item(0)?.extract()?;
    make(&what, &parts.get_slice(1, parts.len()))
}

/// The values of a list, each of which `make` reads.
pub fn list<T, All: FromIterator<T>>(
    given: &Bound<'_, PyAny>,
    make: impl Fn(&Bound<'_, PyAny>) -> PyResult<T>,
) -> PyResult<All> {
    given.cast::<PyList>()?.iter().map(|one| make(&one)).collect()
}

/// Values side by side.
pub fn tuple<'py>(given: &Bound<'py, PyAny>, count: usize) -> PyResult<Bound<'py, PyTuple>> {
    let parts = given.cast::<PyTuple>()?;
    sized(parts, count).cloned()
}

/// A value that may be missing.
pub fn maybe<T>(
    given: &Bound<'_, PyAny>,
    make: impl FnOnce(&Bound<'_, PyAny>) -> PyResult<T>,
) -> PyResult<Option<T>> {
    if given.is_none() {
        return Ok(None);
    }
    let all = given.cast::<PyList>()?;
    match all.len() {
        1 => make(&all.get_item(0)?).map(Some),
        _ => Err(other()),
    }
}

/// The error for what has no way through `pickle`.
pub fn refused<T>(of: &str, field: &str, ty: &str) -> PyResult<T> {
    let message = format!("cannot pickle {of}: its field `{field}` holds {ty}");
    Err(PyTypeError::new_err(message))
}

/// Refuses an object that was kept with other fields than this version of its class has.
pub fn unchanged(of: &str, was: &str, fields: &[&str]) -> PyResult<()> {
    let now = fields.join(", ");
    if was == now {
        return Ok(());
    }
    let message = format!("this {of} was pickled with the fields ({was}), and now it has ({now})");
    Err(PyTypeError::new_err(message))
}
