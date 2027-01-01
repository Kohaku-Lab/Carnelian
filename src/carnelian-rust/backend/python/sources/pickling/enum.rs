//! How a value of an enum goes through `pickle`. It has no pointer itself.

/// What `pickle` keeps of this value.
fn __reduce__(
    &self,
    py: pyo3::Python<'_>,
) -> pyo3::PyResult<{AT}::Again> {
    let from = {AT}::Leaving::of::<Self>(py, "__crn_unpickle")?;
    let parts = Self::crn_parts(&self.value, &from)?;
    Ok(from.again({AT}::PARTS, parts))
}

/// Makes a value again, or something that it holds.
#[staticmethod]
fn __crn_unpickle(
    step: &str,
    given: &pyo3::Bound<'_, pyo3::PyAny>,
) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
    use {AT} as pickled;
    match step {
        pickled::SHARED => pickled::collection(given),
        pickled::PARTS => {
            let value = pickled::named(given, Self::crn_filled)?;
            value.to_python(given.py(), crn::Owns::All)
        }
        _ => Err(pickled::other()),
    }
}
