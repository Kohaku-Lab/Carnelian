//! A distinct scalar is an ordinary number or string in Python.

impl crn::FromPython for {TYPE} {
    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
        given.extract().map(Self)
    }
}

impl crn::ToPython for {TYPE} {
    fn to_python(&self, py: Python<'_>, owns: crn::Owns) -> PyResult<Py<PyAny>> {
        self.0.to_python(py, owns)
    }
}
