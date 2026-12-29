//! A type of another file, which goes over as the binding of that file does it.

impl crn::FromPython for {TYPE} {
    fn from_python(given: &pyo3::Bound<'_, pyo3::PyAny>) -> pyo3::PyResult<Self> {
        given.extract()
    }
}

impl crn::ToPython for {TYPE} {
    fn to_python(
        &self,
        py: pyo3::Python<'_>,
        owns: crn::Owns,
    ) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
        let owns = match owns {
            crn::Owns::Nothing => {BINDING}::crn::Owns::Nothing,
            crn::Owns::Outside => {BINDING}::crn::Owns::Outside,
            crn::Owns::All => {BINDING}::crn::Owns::All,
        };
        {BINDING}::crn::ToPython::to_python(self, py, owns)
    }
}
