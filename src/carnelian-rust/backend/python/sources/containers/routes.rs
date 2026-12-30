//! How a conversion reaches the containers inside a value.

/// A Python argument read after the other arguments are available.
pub enum Later<T> {
    Given(Py<PyAny>),
    Default(T),
}

impl<'a, 'py, T> FromPyObject<'a, 'py> for Later<T> {
    type Error = PyErr;

    fn extract(value: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        Ok(Self::Given(value.to_owned().unbind()))
    }
}

impl<T> Later<T> {
    /// The argument in this call's table, or its independently evaluated default.
    pub fn given(self, py: Python<'_>, objects: &mut Objects, route: impl Route<T>) -> PyResult<Given<T>> {
        let value = match self {
            Self::Default(value) => value,
            Self::Given(object) => route.read(object.bind(py), objects, false)?,
        };
        Ok(Given::new(value))
    }
}

/// Conversion of a value that can contain shared collections.
pub trait Route<T> {
    /// The Rust value for this Python argument.
    fn read(&self, given: &Bound<'_, PyAny>, objects: &mut Objects, mutable: bool) -> PyResult<T>;
    /// The Python value for this Rust result.
    fn write(&self, value: &T, py: Python<'_>, objects: &mut Objects, owns: Owns) -> PyResult<Py<PyAny>>;
}

/// A value with no shared collections inside.
pub struct Leaf;

impl<T: FromPython + ToPython> Route<T> for Leaf {
    fn read(&self, given: &Bound<'_, PyAny>, _: &mut Objects, _: bool) -> PyResult<T> {
        T::from_python(given)
    }

    fn write(&self, value: &T, py: Python<'_>, _: &mut Objects, owns: Owns) -> PyResult<Py<PyAny>> {
        value.to_python(py, owns)
    }
}

/// An occurrence of a collection that can have other names.
pub struct Link<S>(pub S, pub bool);

impl<T: 'static, S: Route<T>> Route<Shared<T>> for Link<S> {
    fn read(&self, given: &Bound<'_, PyAny>, seen: &mut Objects, mutable: bool) -> PyResult<Shared<T>> {
        if mutable {
            if let Ok(refuse) = given.getattr("refuse") {
                refuse.call0()?;
            }
        }
        seen.read(given, mutable, self.1, |seen| self.0.read(given, seen, mutable))
    }

    fn write(&self, value: &Shared<T>, py: Python<'_>, seen: &mut Objects, owns: Owns) -> PyResult<Py<PyAny>> {
        seen.write(py, value, |seen| self.0.write(&*value.borrow(), py, seen, owns))
    }
}

/// A list with containers among its items.
pub struct Rows<S>(pub S);

impl<T, S: Route<T>> Route<Vec<T>> for Rows<S> {
    fn read(&self, given: &Bound<'_, PyAny>, seen: &mut Objects, mutable: bool) -> PyResult<Vec<T>> {
        if given.is_instance_of::<pyo3::types::PyString>() {
            return Err(pyo3::exceptions::PyTypeError::new_err("a list is needed here, and this is a str"));
        }
        let rows = given.cast::<pyo3::types::PySequence>()?;
        rows.try_iter()?.map(|row| self.0.read(&row?, seen, mutable)).collect()
    }

    fn write(&self, value: &Vec<T>, py: Python<'_>, seen: &mut Objects, owns: Owns) -> PyResult<Py<PyAny>> {
        let rows = value.iter().map(|one| self.0.write(one, py, seen, owns.inside()));
        let rows = rows.collect::<PyResult<Vec<_>>>()?;
        closed(py, "ListCopy", pyo3::types::PyList::new(py, rows)?.into_any(), owns)
    }
}

/// A value that may be None.
pub struct Optional<S>(pub S);

impl<T, S: Route<T>> Route<Option<T>> for Optional<S> {
    fn read(&self, given: &Bound<'_, PyAny>, seen: &mut Objects, mutable: bool) -> PyResult<Option<T>> {
        if given.is_none() { return Ok(None); }
        self.0.read(given, seen, mutable).map(Some)
    }

    fn write(&self, value: &Option<T>, py: Python<'_>, seen: &mut Objects, owns: Owns) -> PyResult<Py<PyAny>> {
        match value {
            Some(x) => self.0.write(x, py, seen, owns),
            None => Ok(py.None()),
        }
    }
}
