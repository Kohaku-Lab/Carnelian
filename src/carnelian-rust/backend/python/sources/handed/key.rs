//! A key of a dict that stands right in an object.

impl carnelian_std::own::handed::Key<crn::Here> for {TYPE} {
    fn write(&self, py: pyo3::Python<'_>) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
        self.to_python(py, crn::Owns::All)
    }

    fn read(given: &pyo3::Bound<'_, pyo3::PyAny>) -> pyo3::PyResult<Self> {
        crn::FromPython::from_python(given)
    }
}
