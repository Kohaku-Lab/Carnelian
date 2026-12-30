//! A copy of a Python object's data for a Rust parameter that takes it by value.

impl crn::FromPython for super::{DATA} {
    fn from_python(given: &pyo3::Bound<'_, pyo3::PyAny>) -> pyo3::PyResult<Self> {
        let wrapper = given.cast::<{HANDLE}>()?.try_borrow().map_err(|_| crn::is_twice())?;
        let data = wrapper.handle()?.try_borrow().map_err(|_| crn::is_twice())?;
        Ok(Clone::clone(&*data))
    }
}

impl<'a, 'py> pyo3::FromPyObject<'a, 'py> for super::{DATA} {
    type Error = pyo3::PyErr;

    fn extract(given: pyo3::Borrowed<'a, 'py, pyo3::PyAny>) -> pyo3::PyResult<Self> {
        crn::FromPython::from_python(&given)
    }
}
