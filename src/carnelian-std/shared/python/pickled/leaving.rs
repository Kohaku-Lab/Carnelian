//! The way of a value to `pickle`.

use std::sync::atomic::AtomicBool;

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyList, PyString, PyTuple};

use super::kept::{Kept, Way};
use crate::shared::python::{place, Shared};

/// The step that gives the object itself, from the one that stands for it.
pub const WHOLE: &str = "whole";
/// The step that makes a collection, which something holds.
pub const SHARED: &str = "shared";
/// The step that makes an object or a variant of its parts.
pub const PARTS: &str = "parts";

/// What makes a thing again: a function of Python, which gets a step and what that needs.
pub type Again = (Py<PyAny>, (&'static str, Py<PyAny>));

/// The way of one thing and its parts.
pub struct Leaving<'py> {
    back: Bound<'py, PyAny>,
}

impl<'py> Leaving<'py> {
    /// The way on from a thing that `back` makes again.
    pub(super) fn from_thing(back: Bound<'py, PyAny>) -> Self {
        Self { back }
    }

    /// The way out for a value of this type, whose `back` makes it again.
    pub fn of<T: pyo3::PyTypeInfo>(py: Python<'py>, back: &str) -> PyResult<Self> {
        Ok(Self { back: py.get_type::<T>().getattr(back)? })
    }

    /// The Python that gets it.
    pub fn py(&self) -> Python<'py> {
        self.back.py()
    }

    /// What takes this step with `value` again.
    pub fn again(self, step: &'static str, value: Py<PyAny>) -> Again {
        (self.back.unbind(), (step, value))
    }

    /// The one that stands for the thing at `place`, which `value` holds.
    pub fn kept<T: Send + Sync + 'static>(
        &self,
        step: &'static str,
        place: usize,
        value: T,
        parts: impl Fn(&T, &Leaving<'_>) -> PyResult<Py<PyAny>> + Send + Sync + 'static,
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
            return Ok(found.unbind());
        }

        let one = self.passing(step, value, parts)?;
        known.set_item(place, &one)?;
        Ok(one)
    }

    /// The one that stands for a value of the enum `E` of Python, which `value` is in Rust.
    pub fn variant<E: pyo3::PyTypeInfo, T: Clone + Send + Sync + 'static>(
        &self,
        value: &T,
        parts: fn(&T, &Leaving<'_>) -> PyResult<Py<PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let from = Self::of::<E>(self.py(), "__crn_unpickle")?;
        from.passing(PARTS, value.clone(), parts)
    }

    /// The one that stands for a value without a pointer, which nobody shares.
    fn passing<T: Send + Sync + 'static>(
        &self,
        step: &'static str,
        value: T,
        parts: impl Fn(&T, &Leaving<'_>) -> PyResult<Py<PyAny>> + Send + Sync + 'static,
    ) -> PyResult<Py<PyAny>> {
        let way = Way::Out {
            step,
            parts: Box::new(move |from| parts(&value, from)),
            back: self.back.clone().unbind(),
            was_asked: AtomicBool::new(false),
        };
        Ok(Py::new(self.py(), Kept(way))?.into_any())
    }

    /// A list, a dict or a set that others may have, too.
    pub fn shared<T: Send + Sync + 'static>(
        &self,
        value: &Shared<T>,
        inside: fn(&T, &Leaving<'_>) -> PyResult<Py<PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let parts = move |value: &Shared<T>, from: &Leaving<'_>| inside(&value.borrow(), from);
        self.kept(SHARED, place(value).addr(), value.clone(), parts)
    }

    /// The parts of a value behind the text that says which these are.
    pub fn all(
        &self,
        what: &str,
        parts: impl IntoIterator<Item = PyResult<Py<PyAny>>>,
    ) -> PyResult<Py<PyAny>> {
        let py = self.py();
        let mut all = vec![PyString::intern(py, what).into_any().unbind()];
        for part in parts {
            all.push(part?);
        }
        Ok(PyTuple::new(py, all)?.into_any().unbind())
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
