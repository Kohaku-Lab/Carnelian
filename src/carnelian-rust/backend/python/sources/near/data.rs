//! The data of an object of another file, which comes over as the binding of that file does it.

impl crn::FromPython for {TYPE} {
    fn from_python(given: &pyo3::Bound<'_, pyo3::PyAny>) -> pyo3::PyResult<Self> {
        {BINDING}::crn::FromPython::from_python(given)
    }
}
