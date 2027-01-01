//! A date with a local clock reading and an optional offset in whole minutes.

/// The actual offset of this instant, including any daylight saving or fold adjustment.
fn offset_minutes(given: &Bound<'_, PyAny>) -> PyResult<Option<i64>> {
    let delta = given.call_method0("utcoffset")?;
    if delta.is_none() {
        return Ok(None);
    }

    let span = given.py().import("datetime")?.getattr("timedelta")?;
    let part = |name: &str| span.getattr(name)?.call_method1("__get__", (&delta,))?.extract::<i64>();
    let seconds = part("days")? * 86_400 + part("seconds")?;
    if part("microseconds")? != 0 || seconds % 60 != 0 || seconds.abs() >= 86_400 {
        let message = "the UTC offset must be a whole number of minutes between -1439 and 1439";
        return Err(pyo3::exceptions::PyValueError::new_err(message));
    }
    Ok(Some(seconds / 60))
}

/// A naive or fixed-offset timestamp with microsecond precision.
fn read_datetime(given: &Bound<'_, PyAny>) -> PyResult<{DATA}> {
    let part = |name: &str| given.getattr(name)?.extract::<i64>();
    Ok({DATA}::new(
        part("year")?, part("month")?, part("day")?, part("hour")?,
        part("minute")?, part("second")?, part("microsecond")?, offset_minutes(given)?,
    ))
}

/// A Python timestamp at the same local clock reading and offset.
fn write_datetime(value: &{HANDLE}, py: Python<'_>) -> PyResult<Py<PyAny>> {
    let value = value.borrow();
    let zone = match value.offset_minutes {
        Some(minutes) => {
            let module = py.import("datetime")?;
            let delta = module.getattr("timedelta")?.call1((0, minutes * 60))?;
            Some(module.getattr("timezone")?.call1((delta,))?)
        }
        None => None,
    };

    let parts = (value.year, value.month, value.day, value.hour, value.minute,
        value.second, value.microsecond, zone);
    Ok(class_datetime(py)?.call1(parts)?.unbind())
}
