//! Lists of objects that a function only looks at.

use carnelian_std::own::handed::{Key, Pinned};
use carnelian_std::own::python::Shared as OwnShared;

/// The default of a parameter, which has a pointer.
pub fn fresh<T, W>(one: impl Into<W>) -> Handed<T>
where
    T: Part<Here, Given = Held<W>>,
    W: Whole<Inside = T>,
{
    Handed::Given(Held::whole(one.into()))
}

/// An object for a call, which keeps it where it stands.
pub fn placed<T, W>(given: Handed<T>) -> PyResult<Pinned<W>>
where
    T: Part<Here, Given = Held<W>>,
    W: Whole<Inside = T>,
{
    match given {
        Handed::Default(one) => live(&Held::whole(W::begun(one))),
        Handed::Given(one) => live(&one),
    }
    .map(Fixed::pinned)
}

/// The list or dict of an object for a call, which keeps it where it stands. One of Python would not change.
pub fn standing<W: Whole>(own: Option<&Held<W>>) -> PyResult<Pinned<W>> {
    let message = "the list or dict of an object is needed here, such as `team.players`";
    let error = || pyo3::exceptions::PyTypeError::new_err(message);
    live(own.ok_or_else(error)?).map(Fixed::pinned)
}

impl<T: Part<Here>> Handed<Vec<T>> {
    /// The list of an object, if it is one.
    pub fn own(&self) -> Option<&Held<OwnShared<Vec<T>>>> {
        match self {
            Self::Given(given) => given.own(),
            Self::Default(_) => None,
        }
    }
}

impl<K: Key<Here>, V: Part<Here>> Handed<carnelian_std::Dict<K, V>> {
    /// The dict of an object, if it is one.
    pub fn own(&self) -> Option<&Held<OwnShared<carnelian_std::Dict<K, V>>>> {
        match self {
            Self::Given(given) => given.own(),
            Self::Default(_) => None,
        }
    }
}

/// Lends a list to a call: that of an object where it stands, or copies of what a list of Python has.
///
/// The objects of a list of Python stay borrowed until the call is over. So the copies are never different from
/// them: what would change or move one meanwhile stops.
pub fn lend<T, W, R>(
    py: Python<'_>,
    given: Handed<Vec<T>>,
    call: impl FnOnce(&dyn At<Vec<T>>) -> PyResult<R>,
) -> PyResult<R>
where
    T: Part<Here, Given = Held<W>> + Clone,
    W: Whole<Inside = T>,
{
    let mut given = match given {
        Handed::Default(all) => return call(&carnelian_std::own::Lent::new(&all)),
        Handed::Given(given) => given,
    };
    if let Some(own) = given.own() {
        return call(&*live(own)?.pinned());
    }

    let mut places: Vec<Pinned<W>> = Vec::new();
    for one in given.members(py)? {
        let place = live(one)?.pinned();
        if places.iter().any(|other| other.is_at(&place)) {
            let message = "the same object is given twice, and this would make two of it";
            let repair = "give one of them as copy.copy(...)";
            return Err(pyo3::exceptions::PyTypeError::new_err(format!("{message}; {repair}")));
        }
        places.push(place);
    }

    let kept = run(|| places.iter().map(|one| one.borrow()).collect::<Vec<_>>())?;
    let copies: Vec<T> = kept.iter().map(|one| T::clone(one)).collect();
    call(&carnelian_std::own::Lent::new(&copies))
}

/// A list that a function gives and may keep, for Python.
pub fn own_list<T: Part<Here>>(py: Python<'_>, list: OwnShared<Vec<T>>) -> PyResult<Py<PyAny>> {
    OwnList::made::<T, Here>(py, Held::whole(list))
}

/// A dict that a function gives and may keep, for Python.
pub fn own_dict<K: Key<Here>, V: Part<Here>>(
    py: Python<'_>,
    dict: OwnShared<carnelian_std::Dict<K, V>>,
) -> PyResult<Py<PyAny>> {
    OwnDict::made::<K, V, Here>(py, Held::whole(dict))
}
