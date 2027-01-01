//! How a value of an enum comes from Python and goes there.

impl<'a, 'py> pyo3::FromPyObject<'a, 'py> for super::{ENUM} {
    type Error = pyo3::PyErr;

    fn extract(given: pyo3::Borrowed<'a, 'py, pyo3::PyAny>) -> pyo3::PyResult<Self> {
        Ok(Clone::clone(&given.cast::<{ENUM}>()?.get().value))
    }
}

impl crn::FromPython for super::{ENUM} {
    fn from_python(given: &pyo3::Bound<'_, pyo3::PyAny>) -> pyo3::PyResult<Self> {
        given.extract()
    }
}

impl crn::ToPython for super::{ENUM} {
    fn to_python(
        &self,
        py: pyo3::Python<'_>,
        _owns: crn::Owns,
    ) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
        {CHECK}let base = pyo3::PyClassInitializer::from({ENUM} { value: Clone::clone(self) });
        match self {
{WAYS}
        }
    }
}
