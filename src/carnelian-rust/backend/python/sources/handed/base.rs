//! What stands right inside of something else, for a binding that has some.

use carnelian_std::own::handed::{Fixed, Hands, Held, Name, OwnDict, OwnList, Part, Runs, Whole};
use carnelian_std::own::At;

/// This binding, for how it converts the parts of an object.
pub struct Here;

impl Runs for Here {
    fn run<T>(call: impl FnOnce() -> T) -> PyResult<T> {
        run(call)
    }
}

/// What an object stands for now, or the error for one that stands for nothing any more.
pub fn live<W: Whole>(of: &Held<W>) -> PyResult<Fixed<W>> {
    of.fixed().map_err(pyo3::exceptions::PyRuntimeError::new_err)
}

/// The pointer of an object, for a function that may keep it. What stands in another place has none.
pub fn pointer<W: Whole>(of: &Held<W>) -> PyResult<W> {
    let why = "this stands right inside of another object, and an object of its own is needed here";
    let error = || pyo3::exceptions::PyTypeError::new_err(format!("{why}; give copy.copy(...)"));
    live(of)?.pointer().cloned().ok_or_else(error)
}

/// An argument that the function takes for itself, or borrows from where it stands.
pub enum Handed<T: Part<Here>> {
    /// The default of the parameter.
    Default(T),
    Given(T::Given),
}

impl<'a, 'py, T: Part<Here>> FromPyObject<'a, 'py> for Handed<T> {
    type Error = PyErr;

    fn extract(given: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        T::convert(&given).map(Self::Given)
    }
}

impl<T: Part<Here>> Handed<T> {
    /// Whether it can leave Python. All arguments are asked before the first one goes.
    pub fn ask(mut self, py: Python<'_>, hands: &mut Hands) -> PyResult<Self> {
        if let Self::Given(given) = &mut self {
            T::ask(py, given, hands)?;
        }
        Ok(self)
    }

    /// The thing itself, and what lets the object of Python stand for its new place.
    pub fn take(self, hands: &Hands, to: &str) -> (T, Option<T::Given>) {
        match self {
            Self::Default(one) => (one, None),
            Self::Given(mut given) => (T::take(&mut given, hands, to), Some(given)),
        }
    }
}

/// Lets an object of Python stand for the place where it was put.
pub fn becomes<T: Part<Here>, N: Name<T>>(given: Option<T::Given>, name: impl FnOnce() -> N) {
    if let Some(given) = given {
        T::becomes(given, name());
    }
}

/// What Python sees of a part that gets a name.
pub fn part<T: Part<Here>, N: Name<T>>(
    py: Python<'_>,
    name: impl FnOnce() -> N,
) -> PyResult<Py<PyAny>> {
    T::shown(py, run(name)?)
}
