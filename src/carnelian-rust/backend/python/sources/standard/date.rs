//! Calendar dates without a time of day.

/// A date from the three calendar fields.
fn read_date(given: &Bound<'_, PyAny>) -> PyResult<{DATA}> {
    Ok({DATA}::new(
        given.getattr("year")?.extract()?,
        given.getattr("month")?.extract()?,
        given.getattr("day")?.extract()?,
    ))
}

/// A Python date with no time zone or time component.
fn write_date(value: &{HANDLE}, py: Python<'_>) -> PyResult<Py<PyAny>> {
    let value = value.borrow();
    Ok(class_date(py)?.call1((value.year, value.month, value.day))?.unbind())
}
