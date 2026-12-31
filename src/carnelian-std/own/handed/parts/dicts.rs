//! A dict that stands right in something.

use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::own::at::At;
use crate::own::handed::dicts::OwnDict;
use crate::own::handed::parts::{refused, Key, Name, Part, Runs};
use crate::own::handed::{Hands, Held};
use crate::own::parts::Entry;
use crate::own::python::{shared, Shared};
use crate::Dict;

/// A dict that came from Python.
pub enum Given<K: Key<B>, V: Part<B>, B: Runs> {
    /// Its entries, one by one.
    Entries(Vec<(K, V::Given)>),
    /// A dict of objects. Its entries are those that it has once everything is converted.
    Noted(Py<PyDict>),
    /// The dict of an object, or one that a function gave.
    Own(Held<Shared<Dict<K, V>>>),
}

/// The entries of a dict of Python, by their keys and what `convert` makes of the values.
fn entries<K: Key<B>, V: Part<B>, B: Runs>(
    dict: &Bound<'_, PyDict>,
) -> PyResult<Vec<(K, V::Given)>> {
    dict.iter().map(|(key, one)| Ok((K::read(&key)?, V::convert(&one)?))).collect()
}

impl<K: Key<B>, V: Part<B>, B: Runs> Given<K, V, B> {
    /// The dict of an object, if it is one.
    pub fn own(&self) -> Option<&Held<Shared<Dict<K, V>>>> {
        match self {
            Self::Own(own) => Some(own),
            _ => None,
        }
    }
}

impl<B: Runs, K: Key<B>, V: Part<B>> Part<B> for Dict<K, V> {
    type Given = Given<K, V, B>;

    const IS_VALUE: bool = false;

    fn shown(py: Python<'_>, name: impl Name<Self>) -> PyResult<Py<PyAny>> {
        OwnDict::made::<K, V, B>(py, Held::part(name))
    }

    fn alone(self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        OwnDict::made::<K, V, B>(py, Held::whole(shared(self)))
    }

    fn convert(given: &Bound<'_, PyAny>) -> PyResult<Self::Given> {
        if let Some(own) = OwnDict::held::<K, V>(given) {
            return Ok(Given::Own(own));
        }
        let dict = given.cast::<PyDict>()?;
        match V::IS_VALUE {
            true => entries::<K, V, B>(dict).map(Given::Entries),
            false if dict.is_exact_instance_of::<PyDict>() => {
                Ok(Given::Noted(dict.clone().unbind()))
            }
            false => Err(refused("give a dict; dict(...) makes one".to_owned())),
        }
    }

    fn ask(py: Python<'_>, given: &mut Self::Given, hands: &mut Hands) -> PyResult<()> {
        if let Given::Noted(dict) = given {
            *given = Given::Entries(entries::<K, V, B>(dict.bind(py))?);
        }
        match given {
            Given::Entries(all) => all.iter_mut().try_for_each(|(_, one)| V::ask(py, one, hands)),
            Given::Own(own) => hands.ask(own).map_err(refused),
            Given::Noted(_) => unreachable!("it was read right before"),
        }
    }

    fn take(given: &mut Self::Given, hands: &Hands, to: &str) -> Self {
        match given {
            Given::Entries(all) => {
                let entry = |(key, one): &mut (K, V::Given)| (key.clone(), V::take(one, hands, to));
                all.iter_mut().map(entry).collect()
            }
            Given::Own(own) => hands.take(own, to),
            Given::Noted(_) => unreachable!("it was asked for before"),
        }
    }

    fn becomes(given: Self::Given, name: impl Name<Self>) {
        match given {
            Given::Own(own) => own.becomes(name),
            Given::Entries(all) if !V::IS_VALUE => stand::<K, V, B>(all, &Held::part(name)),
            _ => {}
        }
    }

    fn is_there(given: &Self::Given, place: &dyn At<Self>) -> bool {
        matches!(given, Given::Own(own) if own.stands_at(place))
    }
}

/// Lets what was put into a dict stand for its values.
pub(in crate::own::handed) fn stand<K: Key<B>, V: Part<B>, B: Runs>(
    all: Vec<(K, V::Given)>,
    dict: &Held<Shared<Dict<K, V>>>,
) {
    for (key, one) in all {
        let dict = dict.fixed().expect("it was made or changed right before");
        V::becomes(one, Entry::new(dict, key, "python"));
    }
}
