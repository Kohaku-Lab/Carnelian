//! The way of a value to `pickle`.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyList, PyString, PyTuple};

use super::kept::{Kept, Way};
use crate::shared::python::{place, Shared};

/// Says that the object itself comes back, from the one that stands for it.
pub const WHOLE: &str = "object";
/// Says that a collection comes back, which something holds.
pub const SHARED: &str = "shared";

/// The thing whose parts are read, and what makes those again.
pub struct Leaving<'py> {
    back: Bound<'py, PyAny>,
    at: Option<Bound<'py, Kept>>,
}

impl<'py> Leaving<'py> {
    /// The way on from a thing that `back` makes again.
    pub(super) fn from_thing(back: Bound<'py, PyAny>, at: Bound<'py, Kept>) -> Self {
        Self { back, at: Some(at) }
    }

    /// The way out for a value of this type, whose `back` makes it again.
    pub fn of<T: pyo3::PyTypeInfo>(py: Python<'py>, back: &str) -> PyResult<Self> {
        Ok(Self { back: py.get_type::<T>().getattr(back)?, at: None })
    }

    /// The same for an object that something leads to.
    pub fn to<T: pyo3::PyTypeInfo>(&self, back: &str) -> PyResult<Self> {
        Ok(Self { at: self.at.clone(), ..Self::of::<T>(self.py(), back)? })
    }

    /// The Python that gets it.
    pub fn py(&self) -> Python<'py> {
        self.back.py()
    }

    /// The object of `value`, which makes it again from what `pickle` has.
    pub fn whole(self, value: Py<PyAny>) -> PyResult<(Py<PyAny>, Py<PyTuple>)> {
        let py = self.py();
        let parts = PyTuple::new(py, [PyString::intern(py, WHOLE).into_any().unbind(), value])?;
        Ok((self.back.unbind(), parts.unbind()))
    }

    /// What makes a value again that has no pointer.
    pub fn with(self, parts: Py<PyTuple>) -> (Py<PyAny>, Py<PyTuple>) {
        (self.back.unbind(), parts)
    }

    /// The one that stands for the thing at `place`, which `value` holds.
    pub fn kept<T: Send + Sync + 'static>(
        &self,
        place: usize,
        value: T,
        parts: impl Fn(&T, &Leaving<'_>) -> PyResult<Py<PyTuple>> + Send + Sync + 'static,
    ) -> PyResult<Py<PyAny>> {
        static KNOWN: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        let py = self.py();
        let known = KNOWN.get_or_try_init(py, || {
            let made = py.import("weakref")?.getattr("WeakValueDictionary")?.call0()?;
            PyResult::Ok(made.unbind())
        })?;
        let known = known.bind(py);

        let found = known.call_method1("get", (place,))?;
        if !found.is_none() {
            self.goes_on_to(found.cast()?)?;
            return Ok(found.unbind());
        }

        let one = self.passing(value, parts)?;
        known.set_item(place, &one)?;
        Ok(one)
    }

    /// The one that stands for a value of the enum `E` of Python, which `value` is in Rust.
    pub fn variant<E: pyo3::PyTypeInfo, T: Clone + Send + Sync + 'static>(
        &self,
        value: &T,
        parts: fn(&T, &Leaving<'_>) -> PyResult<Py<PyTuple>>,
    ) -> PyResult<Py<PyAny>> {
        self.to::<E>("__crn_unpickle")?.passing(value.clone(), parts)
    }

    /// The one that stands for a value without a pointer, which nobody shares.
    fn passing<T: Send + Sync + 'static>(
        &self,
        value: T,
        parts: impl Fn(&T, &Leaving<'_>) -> PyResult<Py<PyTuple>> + Send + Sync + 'static,
    ) -> PyResult<Py<PyAny>> {
        let way = Way::Out {
            parts: Box::new(move |from| parts(&value, from)),
            back: self.back.clone().unbind(),
            above: self.at.clone().map(Bound::unbind),
        };
        Ok(Py::new(self.py(), Kept(way))?.into_any())
    }

    /// Refuses a thing that is on the way here already.
    fn goes_on_to(&self, next: &Bound<'_, Kept>) -> PyResult<()> {
        let mut at = self.at.clone();
        while let Some(one) = at {
            if one.is(next) {
                let message = "this leads back to itself, which cannot be pickled";
                return Err(PyValueError::new_err(message));
            }
            at = match &one.get().0 {
                Way::Out { above: Some(above), .. } => Some(above.bind(one.py()).clone()),
                _ => None,
            };
        }
        Ok(())
    }

    /// A list, a dict or a set that others may have, too.
    pub fn shared<T: Send + Sync + 'static>(
        &self,
        value: &Shared<T>,
        inside: fn(&T, &Leaving<'_>) -> PyResult<Py<PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let parts = move |value: &Shared<T>, from: &Leaving<'_>| {
            from.all(SHARED, [inside(&value.borrow(), from)])
        };
        self.kept(place(value).addr(), value.clone(), parts)
    }

    /// The parts of a value behind the text that says which these are.
    pub fn all(
        &self,
        what: &str,
        parts: impl IntoIterator<Item = PyResult<Py<PyAny>>>,
    ) -> PyResult<Py<PyTuple>> {
        let py = self.py();
        let mut all = vec![PyString::intern(py, what).into_any().unbind()];
        for part in parts {
            all.push(part?);
        }
        Ok(PyTuple::new(py, all)?.unbind())
    }

    /// Several values, one after the other.
    pub fn list(
        &self,
        values: impl IntoIterator<Item = PyResult<Py<PyAny>>>,
    ) -> PyResult<Py<PyAny>> {
        let values = values.into_iter().collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(self.py(), values)?.into_any().unbind())
    }

    /// Values side by side.
    pub fn tuple(
        &self,
        values: impl IntoIterator<Item = PyResult<Py<PyAny>>>,
    ) -> PyResult<Py<PyAny>> {
        let values = values.into_iter().collect::<PyResult<Vec<_>>>()?;
        Ok(PyTuple::new(self.py(), values)?.into_any().unbind())
    }

    /// A value that may be missing. One that is there stands in a list, as it may be `None` itself.
    pub fn maybe(&self, value: Option<PyResult<Py<PyAny>>>) -> PyResult<Py<PyAny>> {
        match value {
            Some(one) => self.list([one]),
            None => Ok(self.py().None()),
        }
    }
}
