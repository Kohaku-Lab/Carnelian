//! How each type is shown to Python where it stands, and how Python puts one there.
//!
//! - `lists`, `dicts`, `options`: a part that has others in it

mod dicts;
mod lists;
mod options;

use pyo3::exceptions::{PyRuntimeError, PyTypeError};
use pyo3::prelude::*;

use crate::own::at::At;
use crate::own::guards::Changing;
use crate::own::handed::{Fixed, Hands, Held, Whole};
use crate::own::moving;
use crate::own::parts::Field;

pub(super) use dicts::stand as stand_in;
pub(super) use lists::{stand, Given};

/// The binding of one file. A type of its own, so that each may say how it converts the types of others.
pub trait Runs: Send + Sync + 'static {
    /// Runs lines that may stop, and tells Python when they do.
    fn run<T>(call: impl FnOnce() -> T) -> PyResult<T>;
}

/// A name that Python may get.
pub trait Name<T>: At<T> + Send + Sync + 'static {}

impl<T, N: At<T> + Send + Sync + 'static> Name<T> for N {}

/// A type of which one can stand right inside of something that Python has. `B` is the binding.
///
/// To put one there takes four steps, for everything that moves at once: `convert` each, which may run code of
/// Python; `ask` for each, which can refuse; `take` each; and `becomes`, once it stands there.
pub trait Part<B: Runs>: Sized + Send + Sync + 'static {
    /// What came from Python and has not moved yet.
    type Given;

    /// Whether Python gets a copy of the value, as it does of a number, and never a name for the place.
    const IS_VALUE: bool;

    /// What Python sees of the one with a new name.
    fn shown(py: Python<'_>, name: impl Name<Self>) -> PyResult<Py<PyAny>>;

    /// What Python gets of one that stands alone from now on.
    fn alone(self, py: Python<'_>) -> PyResult<Py<PyAny>>;

    /// Reads what Python gives. A list of objects is only noted.
    fn convert(given: &Bound<'_, PyAny>) -> PyResult<Self::Given>;

    /// Whether it can move. This reads what was only noted, and runs no code of Python.
    fn ask(py: Python<'_>, given: &mut Self::Given, hands: &mut Hands) -> PyResult<()>;

    /// The thing itself. This cannot fail once everything was asked for.
    fn take(given: &mut Self::Given, hands: &Hands, to: &str) -> Self;

    /// Lets the objects of Python stand for the new place, which has a new name.
    fn becomes(given: Self::Given, name: impl Name<Self>);

    /// Whether what Python gives is the one that stands there already.
    fn is_there(_given: &Self::Given, _place: &dyn At<Self>) -> bool {
        false
    }
}

/// A key of a dict, which Python gets as a copy.
pub trait Key<B: Runs>:
    Sized + Clone + std::hash::Hash + Eq + std::fmt::Debug + Send + Sync + 'static
{
    /// The key for Python.
    fn write(&self, py: Python<'_>) -> PyResult<Py<PyAny>>;

    /// The key in Rust.
    fn read(given: &Bound<'_, PyAny>) -> PyResult<Self>;
}

/// The error for what cannot be put somewhere.
pub(super) fn refused(why: String) -> PyErr {
    PyTypeError::new_err(why)
}

/// What an object stands for, or the error for one that stands for nothing any more.
pub(super) fn live<W: Whole>(of: &Held<W>) -> PyResult<Fixed<W>> {
    of.fixed().map_err(PyRuntimeError::new_err)
}

/// Puts what Python gives into the field `name` of an object.
pub fn put<B: Runs, S: 'static, T: Part<B>>(
    given: &Bound<'_, PyAny>,
    of: impl Name<S> + Clone,
    name: &'static str,
    look: fn(&S) -> &T,
    change: fn(&mut S) -> &mut T,
) -> PyResult<()> {
    let mut new = T::convert(given)?;
    let place = || Field::new(of.clone(), name, look, change);
    if B::run(|| T::is_there(&new, &place()))? {
        return Ok(());
    }

    let mut hands = Hands::into(&of);
    T::ask(given.py(), &mut new, &mut hands)?;
    let what = format!("a new {name}");
    let mut inside: Changing<'_, S> = B::run(|| moving::field(&of, name, &what))?;

    // Nothing here can fail. The old one goes last, when nobody looks at the object.
    let old = std::mem::replace(change(&mut inside), T::take(&mut new, &hands, name));
    drop(inside);
    T::becomes(new, place());
    drop(old);
    Ok(())
}
