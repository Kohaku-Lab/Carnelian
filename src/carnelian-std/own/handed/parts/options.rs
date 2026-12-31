//! A part that may be missing.

use pyo3::prelude::*;

use crate::own::at::At;
use crate::own::guards::{Changing, Looking};
use crate::own::handed::parts::{Name, Part, Runs};
use crate::own::handed::Hands;
use crate::own::parts::{Present, Trail};

/// A place that is lent for one question.
struct Asked<'a, T>(&'a dyn At<T>);

impl<T> At<T> for Asked<'_, T> {
    fn borrow(&self) -> Looking<'_, T> {
        self.0.borrow()
    }

    fn borrow_mut(&self) -> Changing<'_, T> {
        self.0.borrow_mut()
    }

    fn trail(&self) -> Option<Trail<'_>> {
        self.0.trail()
    }
}

impl<B: Runs, T: Part<B>> Part<B> for Option<T> {
    type Given = Option<T::Given>;

    const IS_VALUE: bool = T::IS_VALUE;

    fn shown(py: Python<'_>, name: impl Name<Self>) -> PyResult<Py<PyAny>> {
        let is_there = B::run(|| name.borrow().is_some())?;
        match is_there {
            true => T::shown(py, Present::new(name, "python")),
            false => Ok(py.None()),
        }
    }

    fn alone(self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        self.map_or_else(|| Ok(py.None()), |one| one.alone(py))
    }

    fn convert(given: &Bound<'_, PyAny>) -> PyResult<Self::Given> {
        match given.is_none() {
            true => Ok(None),
            false => T::convert(given).map(Some),
        }
    }

    fn ask(py: Python<'_>, given: &mut Self::Given, hands: &mut Hands) -> PyResult<()> {
        given.as_mut().map_or(Ok(()), |one| T::ask(py, one, hands))
    }

    fn take(given: &mut Self::Given, hands: &Hands, to: &str) -> Self {
        given.as_mut().map(|one| T::take(one, hands, to))
    }

    fn becomes(given: Self::Given, name: impl Name<Self>) {
        if let Some(one) = given {
            T::becomes(one, Present::new(name, "python"));
        }
    }

    fn is_there(given: &Self::Given, place: &dyn At<Self>) -> bool {
        let Some(one) = given else { return false };
        place.borrow().is_some() && T::is_there(one, &Present::new(Asked(place), "python"))
    }
}
