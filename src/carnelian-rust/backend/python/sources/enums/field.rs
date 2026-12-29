//! How Python reads what a variant holds.

/// The part `{PYTHON}`.
#[getter]
#[allow(non_snake_case)]
fn get_{PYTHON}(
    itself: pyo3::PyRef<'_, Self>,
    py: pyo3::Python<'_>,
) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
    match &itself.as_super().value {
        super::{ENUM}::{VARIANT} { {FIELD}, .. } => {FIELD}.to_python(py, crn::Owns::Nothing),
        _ => unreachable!("a class has only values of its own variant"),
    }
}
