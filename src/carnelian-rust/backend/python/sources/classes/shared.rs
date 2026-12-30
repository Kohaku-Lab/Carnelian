//! A Python wrapper around one of a class's handles.

impl {TYPE} {
    /// A Python instance holding this object.
    fn wrap(value: super::{TYPE}) -> Self {
        Self { value }
    }
}

impl crn::FromPython for super::{TYPE} {
    fn from_python(given: &pyo3::Bound<'_, pyo3::PyAny>) -> pyo3::PyResult<Self> {
        let object = given.cast::<{TYPE}>()?.try_borrow().map_err(|_| crn::is_twice())?;
        Ok(object.value.clone())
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
        Ok(pyo3::Py::new(py, {TYPE}::wrap(self.clone()))?.into_any())
    }
}
