//! A list that stands right in something.

use pyo3::prelude::*;
use pyo3::types::{PyIterator, PyList, PySequence, PyString, PyTuple};

use crate::own::at::At;
use crate::own::handed::lists::OwnList;
use crate::own::handed::parts::{refused, Name, Part, Runs};
use crate::own::handed::{Hands, Held};
use crate::own::parts::Item;
use crate::own::python::{shared, Shared};

/// A list that came from Python.
pub enum Given<T: Part<B>, B: Runs> {
    /// Its members, one by one.
    Members(Vec<T::Given>),
    /// A list or a tuple of objects. Its members are those that it has once everything is converted.
    Noted(Py<PyAny>),
    /// The list of an object, or one that a function gave.
    Own(Held<Shared<Vec<T>>>),
}

impl<T: Part<B>, B: Runs> Given<T, B> {
    /// The list of an object, if it is one.
    pub fn own(&self) -> Option<&Held<Shared<Vec<T>>>> {
        match self {
            Self::Own(own) => Some(own),
            _ => None,
        }
    }

    /// The members of a list of Python, as they are now. The list of an object has none here.
    pub fn members(&mut self, py: Python<'_>) -> PyResult<&mut [T::Given]> {
        if let Self::Noted(list) = self {
            let list = list.bind(py);
            let members: PyResult<Vec<_>> = match list.cast::<PyList>() {
                Ok(list) => list.iter().map(|one| T::convert(&one)).collect(),
                Err(_) => list.cast::<PyTuple>()?.iter().map(|one| T::convert(&one)).collect(),
            };
            *self = Self::Members(members?);
        }
        match self {
            Self::Members(all) => Ok(all),
            _ => Ok(&mut []),
        }
    }
}

impl<B: Runs, T: Part<B>> Part<B> for Vec<T> {
    type Given = Given<T, B>;

    const IS_VALUE: bool = false;

    fn shown(py: Python<'_>, name: impl Name<Self>) -> PyResult<Py<PyAny>> {
        OwnList::made::<T, B>(py, Held::part(name))
    }

    fn alone(self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        OwnList::made::<T, B>(py, Held::whole(shared(self)))
    }

    fn convert(given: &Bound<'_, PyAny>) -> PyResult<Self::Given> {
        if let Some(own) = OwnList::held::<T>(given) {
            return Ok(Given::Own(own));
        }
        if given.is_instance_of::<PyString>() {
            return Err(refused("a list is needed here, and this is a str".to_owned()));
        }

        let is_list = given.is_exact_instance_of::<PyList>();
        if !T::IS_VALUE && (is_list || given.is_exact_instance_of::<PyTuple>()) {
            return Ok(Given::Noted(given.clone().unbind()));
        }
        if !T::IS_VALUE && !given.is_instance_of::<PyIterator>() {
            return Err(refused("give a list; list(...) makes one".to_owned()));
        }
        if T::IS_VALUE {
            given.cast::<PySequence>()?;
        }
        let members = given.try_iter()?.map(|one| T::convert(&one?));
        members.collect::<PyResult<_>>().map(Given::Members)
    }

    fn ask(py: Python<'_>, given: &mut Self::Given, hands: &mut Hands) -> PyResult<()> {
        if let Given::Own(own) = given {
            return hands.ask(own).map_err(refused);
        }
        given.members(py)?.iter_mut().try_for_each(|one| T::ask(py, one, hands))
    }

    fn take(given: &mut Self::Given, hands: &Hands, to: &str) -> Self {
        match given {
            Given::Members(all) => all.iter_mut().map(|one| T::take(one, hands, to)).collect(),
            Given::Own(own) => hands.take(own, to),
            Given::Noted(_) => unreachable!("it was asked for before"),
        }
    }

    fn becomes(given: Self::Given, name: impl Name<Self>) {
        match given {
            Given::Own(own) => own.becomes(name),
            Given::Members(all) if !T::IS_VALUE => stand::<T, B>(all, &Held::part(name), 0),
            _ => {}
        }
    }

    fn is_there(given: &Self::Given, place: &dyn At<Self>) -> bool {
        matches!(given, Given::Own(own) if own.stands_at(place))
    }
}

/// Lets what was put into a list stand for its items from `first` on.
pub(in crate::own::handed) fn stand<T: Part<B>, B: Runs>(
    all: Vec<T::Given>,
    list: &Held<Shared<Vec<T>>>,
    first: usize,
) {
    for (at, one) in all.into_iter().enumerate() {
        let list = list.fixed().expect("it was made or changed right before");
        T::becomes(one, Item::new(list, (first + at) as i64, "python"));
    }
}
