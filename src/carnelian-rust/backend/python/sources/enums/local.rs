//! A variant with fields that may hold objects from this thread.

/// Whether two values are equal.
fn __eq__(&self, other: &Self) -> pyo3::PyResult<bool> {
    Ok(self.handle()? == other.handle()?)
}

/// The value as a program would write it.
fn __repr__(&self, py: pyo3::Python<'_>) -> pyo3::PyResult<String> {
    match self.handle()? {
{SHOWN}
    }
}

/// The value itself on its creating thread.
fn __copy__(itself: pyo3::PyRef<'_, Self>) -> pyo3::PyResult<pyo3::PyRef<'_, Self>> {
    itself.handle()?;
    Ok(itself)
}

/// The value itself on its creating thread.
fn __deepcopy__<'py>(
    itself: pyo3::PyRef<'py, Self>,
    _known: &pyo3::Bound<'py, pyo3::PyAny>,
) -> pyo3::PyResult<pyo3::PyRef<'py, Self>> {
    Self::__copy__(itself)
}
