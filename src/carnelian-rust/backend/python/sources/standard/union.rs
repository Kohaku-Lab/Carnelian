//! An unambiguous choice between native Python types.

impl FromPython for {UNION} {
    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
{READ}
        Err(pyo3::exceptions::PyTypeError::new_err("expected {TYPES}"))
    }
}

impl ToPython for {UNION} {
    fn to_python(&self, py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>> {
        match self {
{WRITE}
        }
    }
}
