//! Collections shared by the threads of Python.

pub use carnelian_std::shared::python::{shared, Shared};
pub use self::shared as held;

/// The address of a collection retained by this call.
fn place<T>(value: &Shared<T>) -> usize {
    carnelian_std::shared::python::place(value) as usize
}

impl<T: FromPython> FromPython for Shared<T> {
    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(held(T::from_python(given)?))
    }
}

impl<T: ToPython> ToPython for Shared<T> {
    fn to_python(&self, py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>> {
        self.borrow().to_python(py, owns)
    }
}
