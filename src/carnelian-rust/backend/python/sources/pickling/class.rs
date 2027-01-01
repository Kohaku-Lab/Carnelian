//! How `pickle` gets an object. What makes it again comes first.

/// What `pickle` keeps of this object.
fn __reduce__(
    slf: &pyo3::Bound<'_, Self>,
) -> pyo3::PyResult<{AT}::Again> {
    let value: super::{TYPE} = crn::FromPython::from_python(slf.as_any())?;
    let from = Self::crn_leaving(slf.py())?;
    let kept = Self::crn_kept(&value, &from)?;
    Ok(from.again({AT}::WHOLE, kept))
}

/// Makes an object again, or something that it holds.
#[staticmethod]
fn __crn_unpickle(
    step: &str,
    given: &pyo3::Bound<'_, pyo3::PyAny>,
) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
    Self::crn_unpickled(step, given)
}
