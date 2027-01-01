//! How a value of an enum goes through `pickle`. It has no pointer itself.

/// What `pickle` keeps of this value.
fn __reduce__(
    &self,
    py: pyo3::Python<'_>,
) -> pyo3::PyResult<(pyo3::Py<pyo3::PyAny>, pyo3::Py<pyo3::types::PyTuple>)> {
    #[allow(unused_imports)]
    use {AT} as pickled;
    let way = pickled::Leaving::of::<Self>(py, "__crn_unpickle")?;
    let from = &way;
    let parts = match &self.value {
        {OUT}
    };
    let parts = parts?;
    Ok(way.with(parts))
}

/// Makes a value again, or something that it holds.
#[staticmethod]
#[pyo3(signature = (what, *parts))]
fn __crn_unpickle(
    what: &str,
    parts: &pyo3::Bound<'_, pyo3::types::PyTuple>,
) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
    use {AT} as pickled;
    let value = match what {
        pickled::SHARED => return pickled::collection(parts),
        {BACK}
        _ => {
            let message = format!("this version of {PYTHON} has no {what}");
            return Err(pyo3::exceptions::PyTypeError::new_err(message));
        }
    };
    value.to_python(parts.py(), crn::Owns::All)
}
