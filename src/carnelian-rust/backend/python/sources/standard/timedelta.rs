//! Normalized spans of time without a floating-point conversion.

/// A span with a signed number of days and a nonnegative time of day.
fn read_timedelta(given: &Bound<'_, PyAny>) -> PyResult<{DATA}> {
    let days = given.getattr("days")?.extract()?;
    let seconds = given.getattr("seconds")?.extract()?;
    let micros = given.getattr("microseconds")?.extract()?;
    Ok({DATA}::new(days, seconds, micros, 0, 0, 0, 0))
}

/// A Python duration expressed in whole days, seconds and microseconds.
fn write_timedelta(value: &{HANDLE}, py: Python<'_>) -> PyResult<Py<PyAny>> {
    let value = value.borrow();
    let parts = (value.days, value.seconds, value.microseconds);
    Ok(class_timedelta(py)?.call1(parts)?.unbind())
}
