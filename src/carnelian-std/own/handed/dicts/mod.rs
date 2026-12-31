//! The dict of Python that is the dict of an object: what changes here changes there.
//!
//! - `table`: what it does with the entries, whatever types they are of

mod table;

use std::any::Any;

use pyo3::exceptions::PyKeyError;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyList, PyTuple};
use pyo3::IntoPyObjectExt;

use crate::own::handed::parts::{Key, Part, Runs};
use crate::own::handed::Held;
use crate::own::python::Shared;
use crate::Dict;
use table::{Table, TableOf};

/// A dict right inside of an object. Python uses it like any dict.
#[pyclass(frozen, mapping, name = "OwnDict", module = "carnelian")]
pub struct OwnDict {
    table: Box<dyn Table>,
}

impl OwnDict {
    /// The object of Python for a dict.
    pub fn made<K: Key<B>, V: Part<B>, B: Runs>(
        py: Python<'_>,
        held: Held<Shared<Dict<K, V>>>,
    ) -> PyResult<Py<PyAny>> {
        static KNOWN: PyOnceLock<()> = PyOnceLock::new();
        KNOWN.get_or_try_init(py, || {
            let kind = py.import("collections.abc")?.getattr("MutableMapping")?;
            kind.call_method1("register", (py.get_type::<Self>(),)).map(|_| ())
        })?;
        Ok(Py::new(py, Self { table: Box::new(TableOf::<K, V, B>::new(held)) })?.into_any())
    }

    /// What it stands for, if this is a dict of such entries.
    pub fn held<K: Send + Sync + 'static, V: Send + Sync + 'static>(
        given: &Bound<'_, PyAny>,
    ) -> Option<Held<Shared<Dict<K, V>>>> {
        let one = given.cast::<Self>().ok()?;
        let held: &dyn Any = one.get().table.held();
        held.downcast_ref().cloned()
    }

    /// A dict of Python with these entries.
    fn dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let dict = PyDict::new(py);
        for key in self.table.keys(py)? {
            let key = key.into_bound(py);
            if let Some(value) = self.table.get(&key)? {
                dict.set_item(key, value)?;
            }
        }
        Ok(dict)
    }
}

/// The error for a key that is not there.
fn missing(key: &Bound<'_, PyAny>) -> PyErr {
    PyKeyError::new_err(key.clone().unbind())
}

/// The same as a dict of Python, for one of these too.
fn as_dict<'py>(other: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
    match other.cast::<OwnDict>() {
        Ok(one) => one.get().dict(other.py()).map(|dict| Some(dict.into_any())),
        Err(_) => Ok(other.is_instance_of::<PyDict>().then(|| other.clone())),
    }
}

#[pymethods]
impl OwnDict {
    /// The number of entries.
    fn __len__(&self) -> PyResult<usize> {
        self.table.len()
    }

    /// The value of a key where it stands.
    fn __getitem__(&self, key: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.table.get(key)?.ok_or_else(|| missing(key))
    }

    /// Puts a value under a key.
    fn __setitem__(&self, key: &Bound<'_, PyAny>, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.table.set(key, value)
    }

    /// Drops an entry.
    fn __delitem__(&self, key: &Bound<'_, PyAny>) -> PyResult<()> {
        match self.table.remove(key)? {
            true => Ok(()),
            false => Err(missing(key)),
        }
    }

    /// Whether it has this.
    fn __contains__(&self, key: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(self.table.get(key)?.is_some())
    }

    /// The keys that it has now.
    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(PyList::new(py, self.table.keys(py)?)?.try_iter()?.into_any())
    }

    /// Whether the other one has the same in it.
    fn __eq__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        match as_dict(other)? {
            Some(other) => self.dict(py)?.eq(other)?.into_py_any(py),
            None => Ok(py.NotImplemented()),
        }
    }

    /// A dict of Python with the entries of both.
    fn __or__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        match as_dict(other)? {
            Some(other) => Ok(self.dict(py)?.into_any().bitor(other)?.unbind()),
            None => Ok(py.NotImplemented()),
        }
    }

    /// Puts the entries of another one there.
    fn __ior__(&self, all: &Bound<'_, PyAny>) -> PyResult<()> {
        self.table.update(all)
    }

    /// The text that Python shows.
    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.dict(py)?.repr()?.extract()
    }

    /// A copy that belongs to Python. What stands in it stays where it is.
    fn __copy__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        self.dict(py)
    }

    /// A copy with copies of everything in it.
    fn __deepcopy__<'py>(
        &self,
        py: Python<'py>,
        known: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        py.import("copy")?.call_method1("deepcopy", (self.dict(py)?, known))
    }

    /// The same as `copy.copy`.
    fn copy<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        self.dict(py)
    }

    /// The keys that it has now.
    fn keys<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.dict(py)?.call_method0("keys")
    }

    /// The values that it has now.
    fn values<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.dict(py)?.call_method0("values")
    }

    /// The entries that it has now.
    fn items<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.dict(py)?.call_method0("items")
    }

    /// The value of a key, or the default.
    #[pyo3(signature = (key, default = None, /))]
    fn get(&self, key: &Bound<'_, PyAny>, default: Option<Py<PyAny>>) -> PyResult<Py<PyAny>> {
        let found = self.table.get(key)?;
        Ok(found.or(default).unwrap_or_else(|| key.py().None()))
    }

    /// Takes the value of a key out.
    #[pyo3(signature = (key, *default))]
    fn pop(&self, key: &Bound<'_, PyAny>, default: &Bound<'_, PyTuple>) -> PyResult<Py<PyAny>> {
        match self.table.pop(key)? {
            Some(one) => Ok(one),
            None => default.get_item(0).map(Bound::unbind).map_err(|_| missing(key)),
        }
    }

    /// Takes the last entry out.
    fn popitem(&self, py: Python<'_>) -> PyResult<(Py<PyAny>, Py<PyAny>)> {
        let empty = || PyKeyError::new_err("popitem(): dictionary is empty");
        let key = self.table.keys(py)?.pop().ok_or_else(empty)?;
        let value = self.table.pop(key.bind(py))?.ok_or_else(empty)?;
        Ok((key, value))
    }

    /// The value of a key, which is put there if there is none.
    fn setdefault(&self, key: &Bound<'_, PyAny>, value: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        if self.table.get(key)?.is_none() {
            self.table.set(key, value)?;
        }
        self.__getitem__(key)
    }

    /// Puts the entries of another one there, all or none.
    #[pyo3(signature = (all = None, /, **named))]
    fn update(
        &self,
        all: Option<&Bound<'_, PyAny>>,
        named: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<()> {
        let Some(named) = named else {
            return all.map_or(Ok(()), |all| self.table.update(all));
        };

        // Both are one change, so that none of it is done when one entry cannot move.
        let both = PyDict::new(named.py());
        if let Some(all) = all {
            both.call_method1("update", (all,))?;
        }
        both.update(named.as_mapping())?;
        self.table.update(&both)
    }

    /// Drops everything in it.
    fn clear(&self) -> PyResult<()> {
        self.table.clear()
    }
}
