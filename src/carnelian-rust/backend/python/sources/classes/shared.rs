//! A Python wrapper around one of a class's handles.

impl {TYPE} {
    /// The object that this Python instance refers to.
    fn handle(&self) -> pyo3::PyResult<&super::{TYPE}> {
        {GET}
    }

    /// A Python instance holding this object.
    fn wrap(value: super::{TYPE}) -> Self {
        Self { {VALUE} }
    }
}

impl crn::FromPython for super::{TYPE} {
    fn from_python(given: &pyo3::Bound<'_, pyo3::PyAny>) -> pyo3::PyResult<Self> {
        let object = given.cast::<{TYPE}>()?.try_borrow().map_err(|_| crn::is_twice())?;
        object.handle().cloned()
    }
}

impl<'a, 'py> pyo3::FromPyObject<'a, 'py> for super::{TYPE} {
    type Error = pyo3::PyErr;

    fn extract(given: pyo3::Borrowed<'a, 'py, pyo3::PyAny>) -> pyo3::PyResult<Self> {
        crn::FromPython::from_python(&given)
    }
}

impl crn::ToPython for super::{TYPE} {
    fn to_python(
        &self,
        py: pyo3::Python<'_>,
        _: crn::Owns,
    ) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
{MAKE}
    }
}
