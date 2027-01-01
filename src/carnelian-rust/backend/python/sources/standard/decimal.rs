//! Decimal values with their exact coefficient, sign and scale.

/// A finite Decimal within the standard library's decimal range.
fn read_decimal(given: &Bound<'_, PyAny>) -> PyResult<{DATA}> {
    let text = given.str()?.extract::<String>()?;
    let decimal = {MODULE_PATH}::parse_decimal(&text)
        .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?;
    let data = decimal.borrow().clone();
    Ok(data)
}

/// The exact decimal value, independent of the current Python decimal context.
fn write_decimal(value: &{HANDLE}, py: Python<'_>) -> PyResult<Py<PyAny>> {
    Ok(class_decimal(py)?.call1((value.text(),))?.unbind())
}
