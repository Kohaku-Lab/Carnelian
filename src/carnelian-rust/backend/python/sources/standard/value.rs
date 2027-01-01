//! The native Python class and both directions of a standard value handle.

impl FromPython for {DATA} {
    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
        let class = {CLASS}(given.py())?;
        if !given.get_type().is(&class) {
            return Err(pyo3::exceptions::PyTypeError::new_err("expected {MODULE}.{NAME}"));
        }
        {READ}(given)
    }
}

impl ToPython for {DATA} {
    fn to_python(&self, py: Python<'_>, _: Owns) -> PyResult<Py<PyAny>> {
        {WRITE}(&{HANDLE}::from(self.clone()), py)
    }
}

impl FromPython for {HANDLE} {
    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
        {DATA}::from_python(given).map(Self::from)
    }
}

impl ToPython for {HANDLE} {
    fn to_python(&self, py: Python<'_>, _: Owns) -> PyResult<Py<PyAny>> {
        {WRITE}(self, py)
    }
}

/// The Python class corresponding to this standard value.
fn {CLASS}(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    static CLASS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let class = CLASS.get_or_try_init(py, || -> PyResult<_> {
        Ok(py.import("{MODULE}")?.getattr("{NAME}")?.unbind())
    })?;
    Ok(class.bind(py).clone())
}
