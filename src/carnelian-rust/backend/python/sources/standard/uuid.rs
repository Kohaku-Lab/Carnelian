//! UUIDs in network byte order.

/// The sixteen bytes of a UUID in big-endian order.
fn read_uuid(given: &Bound<'_, PyAny>) -> PyResult<{DATA}> {
    let text = given.getattr("hex")?.extract::<String>()?;
    let uuid = {MODULE_PATH}::parse_uuid(&text)
        .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?;
    let data = uuid.borrow().clone();
    Ok(data)
}

/// A UUID with all of its original bits, including the version and variant.
fn write_uuid(value: &{HANDLE}, py: Python<'_>) -> PyResult<Py<PyAny>> {
    let bytes = value.as_bytes();
    let bytes = pyo3::types::PyBytes::new(py, &bytes);
    Ok(class_uuid(py)?.call1((py.None(), bytes))?.unbind())
}
