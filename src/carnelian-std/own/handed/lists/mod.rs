//! The list of Python that is the list of an object: what changes here changes there.
//!
//! - `rows`: what it does with the items, whatever type they are of

mod rows;

use std::any::Any;

use pyo3::exceptions::{PyIndexError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyList, PySlice, PyTuple};
use pyo3::IntoPyObjectExt;

use crate::own::handed::parts::{Part, Runs};
use crate::own::handed::Held;
use crate::own::python::Shared;
use rows::{RowOf, Rows};

/// A list right inside of an object. Python uses it like any list.
#[pyclass(frozen, sequence, name = "OwnList", module = "carnelian")]
pub struct OwnList {
    rows: Box<dyn Rows>,
}

impl OwnList {
    /// The object of Python for a list.
    pub fn made<T: Part<B>, B: Runs>(
        py: Python<'_>,
        held: Held<Shared<Vec<T>>>,
    ) -> PyResult<Py<PyAny>> {
        static KNOWN: PyOnceLock<()> = PyOnceLock::new();
        KNOWN.get_or_try_init(py, || {
            let kind = py.import("collections.abc")?.getattr("MutableSequence")?;
            kind.call_method1("register", (py.get_type::<Self>(),)).map(|_| ())
        })?;
        Ok(Py::new(py, Self { rows: Box::new(RowOf::<T, B>::new(held)) })?.into_any())
    }

    /// What it stands for, if this is a list of such items.
    pub fn held<T: Send + Sync + 'static>(
        given: &Bound<'_, PyAny>,
    ) -> Option<Held<Shared<Vec<T>>>> {
        let one = given.cast::<Self>().ok()?;
        let held: &dyn Any = one.get().rows.held();
        held.downcast_ref().cloned()
    }

    /// The place of an item, counted from the end when it is negative.
    fn place(&self, at: isize) -> PyResult<usize> {
        let len = self.rows.len()?;
        let place = if at < 0 { at + len as isize } else { at };
        let found = usize::try_from(place).ok().filter(|place| *place < len);
        found.ok_or_else(|| PyIndexError::new_err("list index out of range"))
    }

    /// A list of Python with these items.
    fn list<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let items = (0..self.rows.len()?).map(|at| self.rows.get(py, at));
        PyList::new(py, items.collect::<PyResult<Vec<_>>>()?)
    }
}

/// The same as a list of Python, for one of these too.
fn as_list<'py>(other: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
    match other.cast::<OwnList>() {
        Ok(one) => one.get().list(other.py()).map(|list| Some(list.into_any())),
        Err(_) => Ok(other.is_instance_of::<PyList>().then(|| other.clone())),
    }
}

/// The number of one item. A slice cannot be given other items so far.
fn one_place(at: &Bound<'_, PyAny>) -> PyResult<isize> {
    if at.is_instance_of::<PySlice>() {
        let message = "a slice of this list cannot be changed; change its items one by one";
        return Err(PyTypeError::new_err(message));
    }
    at.extract()
}

#[pymethods]
impl OwnList {
    /// The number of items.
    fn __len__(&self) -> PyResult<usize> {
        self.rows.len()
    }

    /// An item where it stands, or a list of Python for a slice.
    fn __getitem__(&self, py: Python<'_>, at: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        match at.is_instance_of::<PySlice>() {
            true => Ok(self.list(py)?.as_any().get_item(at)?.unbind()),
            false => self.rows.get(py, self.place(at.extract()?)?),
        }
    }

    /// Puts another item in the place of one.
    fn __setitem__(&self, at: &Bound<'_, PyAny>, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.rows.set(self, one_place(at)?, value)
    }

    /// Drops an item.
    fn __delitem__(&self, at: &Bound<'_, PyAny>) -> PyResult<()> {
        let place = self.place(one_place(at)?)?;
        self.rows.remove(place, "del").map(drop)
    }

    /// Whether it has this.
    fn __contains__(&self, py: Python<'_>, value: &Bound<'_, PyAny>) -> PyResult<bool> {
        self.list(py)?.contains(value)
    }

    /// Whether the other one has the same in it.
    fn __eq__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        match as_list(other)? {
            Some(other) => self.list(py)?.eq(other)?.into_py_any(py),
            None => Ok(py.NotImplemented()),
        }
    }

    /// A list of Python with the items of both.
    fn __add__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        match as_list(other)? {
            Some(other) => Ok(self.list(py)?.into_any().add(other)?.unbind()),
            None => Ok(py.NotImplemented()),
        }
    }

    /// The same, where the other one comes first.
    fn __radd__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        match as_list(other)? {
            Some(other) => Ok(other.add(self.list(py)?)?.unbind()),
            None => Ok(py.NotImplemented()),
        }
    }

    /// Puts the items of another one behind these.
    fn __iadd__(&self, all: &Bound<'_, PyAny>) -> PyResult<()> {
        self.rows.extend(all)
    }

    /// The text that Python shows.
    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.list(py)?.repr()?.extract()
    }

    /// A copy that belongs to Python. What stands in it stays where it is.
    fn __copy__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        self.list(py)
    }

    /// A copy with copies of everything in it.
    fn __deepcopy__<'py>(
        &self,
        py: Python<'py>,
        known: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        py.import("copy")?.call_method1("deepcopy", (self.list(py)?, known))
    }

    /// The same as `copy.copy`.
    fn copy<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        self.list(py)
    }

    /// Puts an item behind the others.
    fn append(&self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.rows.insert(None, value)
    }

    /// Puts an item before another one.
    fn insert(&self, index: isize, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.rows.insert(Some(index), value)
    }

    /// Puts several items behind the others.
    fn extend(&self, values: &Bound<'_, PyAny>) -> PyResult<()> {
        self.rows.extend(values)
    }

    /// Takes an item out.
    #[pyo3(signature = (index = -1, /))]
    fn pop(&self, py: Python<'_>, index: isize) -> PyResult<Py<PyAny>> {
        if self.rows.len()? == 0 {
            return Err(PyIndexError::new_err("pop from empty list"));
        }
        let place = self.place(index).map_err(|_| PyIndexError::new_err("pop index out of range"));
        self.rows.pop(py, place?)
    }

    /// Drops the first item that is equal to this.
    fn remove(&self, py: Python<'_>, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let missing = |_| PyValueError::new_err("list.remove(x): x not in list");
        let place = self.list(py)?.index(value).map_err(missing)?;
        self.rows.remove(self.place(place as isize)?, "remove()").map(drop)
    }

    /// The place of the first item that is equal to this.
    #[pyo3(signature = (*args))]
    fn index<'py>(
        &self,
        py: Python<'py>,
        args: &Bound<'py, PyTuple>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.list(py)?.call_method1("index", args)
    }

    /// How many items are equal to this.
    fn count<'py>(
        &self,
        py: Python<'py>,
        value: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.list(py)?.call_method1("count", (value,))
    }

    /// Drops everything in it.
    fn clear(&self) -> PyResult<()> {
        self.rows.clear()
    }

    /// Turns the order around.
    fn reverse(&self) -> PyResult<()> {
        self.rows.order(&mut |len| Ok((0..len).rev().collect()), "reverse()")
    }

    /// Puts the items in order.
    #[pyo3(signature = (*, key = None, reverse = false))]
    fn sort(&self, py: Python<'_>, key: Option<&Bound<'_, PyAny>>, reverse: bool) -> PyResult<()> {
        let mut sorted = |_: usize| {
            let items = self.list(py)?;
            let keys = match key.filter(|key| !key.is_none()) {
                Some(key) => {
                    let keys = items.iter().map(|one| key.call1((one,)));
                    PyList::new(py, keys.collect::<PyResult<Vec<_>>>()?)?
                }
                None => items,
            };

            // Python puts the numbers in order, so that equal ones stay as they are.
            let how = PyDict::new(py);
            how.set_item("key", keys.getattr("__getitem__")?)?;
            how.set_item("reverse", reverse)?;
            let numbers = PyList::new(py, 0..keys.len())?;
            numbers.call_method("sort", (), Some(&how))?;
            numbers.extract()
        };
        self.rows.order(&mut sorted, "sort()")
    }
}
