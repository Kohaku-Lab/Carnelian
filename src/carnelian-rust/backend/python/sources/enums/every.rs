//! What the class of every enum has. The values never change, so a copy is the value itself.

/// Whether two values are the same.
fn __eq__(&self, other: &Self) -> bool {
    self.value == other.value
}

/// The value as a program would write it.
fn __repr__(&self, py: pyo3::Python<'_>) -> pyo3::PyResult<String> {
    let _ = py;
    match &self.value {
{SHOWN}
    }
}

/// The value itself.
fn __copy__(itself: pyo3::Py<Self>) -> pyo3::Py<Self> {
    itself
}

/// The value itself.
fn __deepcopy__(itself: pyo3::Py<Self>, _known: &pyo3::Bound<'_, pyo3::PyAny>) -> pyo3::Py<Self> {
    itself
}
