//! Objects and collections on their way through `pickle`.
//!
//! Python gets another wrapper each time that it asks for the same object, and `pickle` knows things by their
//! wrapper. So what has a pointer goes as a `Kept`, of which there is one for each thing while somebody has it. What
//! was one thing is one again.

use std::any::Any;
use std::sync::OnceLock;

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyList, PyString, PyTuple};

use super::{place, Shared};

/// A value of Rust, whatever its type.
type Value = Box<dyn Any + Send + Sync>;

/// What reads the parts of a thing.
type Reads = Box<dyn Fn(&Leaving<'_>) -> PyResult<Py<PyTuple>> + Send + Sync>;

/// One thing that several others may lead to.
#[pyclass(frozen, weakref, name = "Kept", module = "carnelian")]
pub struct Kept(Way);

/// Where it goes.
enum Way {
    /// To `pickle`.
    Out {
        /// Reads what is in it.
        parts: Reads,
        /// What makes it again.
        back: Py<PyAny>,
        /// What led to it first.
        above: Option<Py<Kept>>,
    },
    /// Back to Rust.
    In {
        /// What is in it, for the first one that says its type.
        raw: Option<Py<PyAny>>,
        made: OnceLock<Value>,
    },
}

#[pymethods]
impl Kept {
    /// What makes it again, and from what.
    fn __reduce__(slf: &Bound<'_, Self>) -> PyResult<(Py<PyAny>, Py<PyTuple>)> {
        let Way::Out { parts, back, .. } = &slf.get().0 else {
            return Err(PyTypeError::new_err("only what Carnelian pickles holds one of these"));
        };
        let py = slf.py();
        let from = Leaving { back: back.bind(py).clone(), at: Some(slf.clone()) };
        Ok((back.clone_ref(py), parts(&from)?))
    }
}

/// The thing whose parts are read, and what makes those again.
pub struct Leaving<'py> {
    back: Bound<'py, PyAny>,
    at: Option<Bound<'py, Kept>>,
}

impl<'py> Leaving<'py> {
    /// The way out for a value of this type, whose `back` makes it again.
    pub fn of<T: pyo3::PyTypeInfo>(py: Python<'py>, back: &str) -> PyResult<Self> {
        Ok(Self { back: py.get_type::<T>().getattr(back)?, at: None })
    }

    /// The same for an object that something leads to.
    pub fn to<T: pyo3::PyTypeInfo>(&self, back: &str) -> PyResult<Self> {
        Ok(Self { at: self.at.clone(), ..Self::of::<T>(self.py(), back)? })
    }

    /// The Python that gets it.
    pub fn py(&self) -> Python<'py> {
        self.back.py()
    }

    /// The object of `value`, which makes it again from what `pickle` has.
    pub fn whole(self, value: Py<PyAny>) -> PyResult<(Py<PyAny>, Py<PyTuple>)> {
        let py = self.py();
        let parts = PyTuple::new(py, [PyString::intern(py, WHOLE).into_any().unbind(), value])?;
        Ok((self.back.unbind(), parts.unbind()))
    }

    /// What makes a value again that has no pointer.
    pub fn with(self, parts: Py<PyTuple>) -> (Py<PyAny>, Py<PyTuple>) {
        (self.back.unbind(), parts)
    }

    /// The one that stands for the thing at `place`, which `value` holds.
    pub fn kept<T: Send + Sync + 'static>(
        &self,
        place: usize,
        value: T,
        parts: impl Fn(&T, &Leaving<'_>) -> PyResult<Py<PyTuple>> + Send + Sync + 'static,
    ) -> PyResult<Py<PyAny>> {
        static KNOWN: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        let py = self.py();
        let known = KNOWN.get_or_try_init(py, || {
            let made = py.import("weakref")?.getattr("WeakValueDictionary")?.call0()?;
            PyResult::Ok(made.unbind())
        })?;
        let known = known.bind(py);

        let found = known.call_method1("get", (place,))?;
        if !found.is_none() {
            self.goes_on_to(found.cast()?)?;
            return Ok(found.unbind());
        }

        let way = Way::Out {
            parts: Box::new(move |from| parts(&value, from)),
            back: self.back.clone().unbind(),
            above: self.at.clone().map(Bound::unbind),
        };
        let one = Bound::new(py, Kept(way))?;
        known.set_item(place, &one)?;
        Ok(one.into_any().unbind())
    }

    /// Refuses a thing that is on the way here already.
    fn goes_on_to(&self, next: &Bound<'_, Kept>) -> PyResult<()> {
        let mut at = self.at.clone();
        while let Some(one) = at {
            if one.is(next) {
                let message = "this leads back to itself, which cannot be pickled";
                return Err(PyValueError::new_err(message));
            }
            at = match &one.get().0 {
                Way::Out { above: Some(above), .. } => Some(above.bind(one.py()).clone()),
                _ => None,
            };
        }
        Ok(())
    }

    /// A list, a dict or a set that others may have, too.
    pub fn shared<T: Send + Sync + 'static>(
        &self,
        value: &Shared<T>,
        inside: fn(&T, &Leaving<'_>) -> PyResult<Py<PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let parts = move |value: &Shared<T>, from: &Leaving<'_>| {
            from.all(SHARED, [inside(&value.borrow(), from)])
        };
        self.kept(place(value).addr(), value.clone(), parts)
    }

    /// The parts of a value behind the text that says which these are.
    pub fn all(
        &self,
        what: &str,
        parts: impl IntoIterator<Item = PyResult<Py<PyAny>>>,
    ) -> PyResult<Py<PyTuple>> {
        let py = self.py();
        let mut all = vec![PyString::intern(py, what).into_any().unbind()];
        for part in parts {
            all.push(part?);
        }
        Ok(PyTuple::new(py, all)?.unbind())
    }

    /// Several values, one after the other.
    pub fn list(
        &self,
        values: impl IntoIterator<Item = PyResult<Py<PyAny>>>,
    ) -> PyResult<Py<PyAny>> {
        let values = values.into_iter().collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(self.py(), values)?.into_any().unbind())
    }

    /// Values side by side.
    pub fn tuple(
        &self,
        values: impl IntoIterator<Item = PyResult<Py<PyAny>>>,
    ) -> PyResult<Py<PyAny>> {
        let values = values.into_iter().collect::<PyResult<Vec<_>>>()?;
        Ok(PyTuple::new(self.py(), values)?.into_any().unbind())
    }

    /// A value that may be missing. One that is there stands in a list, as it may be `None` itself.
    pub fn maybe(&self, value: Option<PyResult<Py<PyAny>>>) -> PyResult<Py<PyAny>> {
        match value {
            Some(one) => self.list([one]),
            None => Ok(self.py().None()),
        }
    }
}

/// Says that the object itself comes back, from the one that stands for it.
pub const WHOLE: &str = "object";
/// Says that a collection comes back, which something holds.
pub const SHARED: &str = "shared";

/// What stands for an object that is made again.
pub fn object<T: Send + Sync + 'static>(py: Python<'_>, value: T) -> PyResult<Py<PyAny>> {
    let made = OnceLock::from(Box::new(value) as Value);
    Ok(Py::new(py, Kept(Way::In { raw: None, made }))?.into_any())
}

/// What stands for a collection, until something says the type of it.
pub fn collection(parts: &Bound<'_, PyTuple>) -> PyResult<Py<PyAny>> {
    let raw = Some(sized(parts, 1)?.get_item(0)?.unbind());
    let one = Kept(Way::In { raw, made: OnceLock::new() });
    Ok(Py::new(parts.py(), one)?.into_any())
}

/// The value for which one stands. The first one that asks makes it.
pub fn back<T: Clone + Send + Sync + 'static>(
    given: &Bound<'_, PyAny>,
    make: impl FnOnce(&Bound<'_, PyAny>) -> PyResult<T>,
) -> PyResult<T> {
    let one = given.cast::<Kept>()?;
    let Way::In { raw, made } = &one.get().0 else { return Err(other()) };
    if let (None, Some(raw)) = (made.get(), raw) {
        let value = make(raw.bind(given.py()))?;
        // Nobody else makes it meanwhile, unless code of Python runs, and then the first one counts.
        let _ = made.set(Box::new(value));
    }
    made.get().and_then(|made| made.downcast_ref::<T>()).cloned().ok_or_else(other)
}

/// Another type than what reads it has.
pub fn known<T: Clone + Send + Sync + 'static>(given: &Bound<'_, PyAny>) -> PyResult<T> {
    back(given, |_| Err(other()))
}

/// The error for something that does not come from `pickle`, or not from this version of a program.
fn other() -> PyErr {
    PyTypeError::new_err("this was pickled as something else")
}

/// The parts, if there are as many.
pub fn sized<'a, 'py>(
    parts: &'a Bound<'py, PyTuple>,
    count: usize,
) -> PyResult<&'a Bound<'py, PyTuple>> {
    (parts.len() == count).then_some(parts).ok_or_else(other)
}

/// What `make` gives for the parts behind a text.
pub fn named<T>(
    given: &Bound<'_, PyAny>,
    make: impl FnOnce(&str, &Bound<'_, PyTuple>) -> PyResult<T>,
) -> PyResult<T> {
    let parts = given.cast::<PyTuple>()?;
    let what: String = parts.get_item(0)?.extract()?;
    make(&what, &parts.get_slice(1, parts.len()))
}

/// The values of a list, each of which `make` reads.
pub fn list<T, All: FromIterator<T>>(
    given: &Bound<'_, PyAny>,
    make: impl Fn(&Bound<'_, PyAny>) -> PyResult<T>,
) -> PyResult<All> {
    given.cast::<PyList>()?.iter().map(|one| make(&one)).collect()
}

/// Values side by side.
pub fn tuple<'py>(given: &Bound<'py, PyAny>, count: usize) -> PyResult<Bound<'py, PyTuple>> {
    let parts = given.cast::<PyTuple>()?;
    sized(parts, count).cloned()
}

/// A value that may be missing.
pub fn maybe<T>(
    given: &Bound<'_, PyAny>,
    make: impl FnOnce(&Bound<'_, PyAny>) -> PyResult<T>,
) -> PyResult<Option<T>> {
    if given.is_none() {
        return Ok(None);
    }
    let all = given.cast::<PyList>()?;
    match all.len() {
        1 => make(&all.get_item(0)?).map(Some),
        _ => Err(other()),
    }
}

/// The error for what has no way through `pickle`.
pub fn refused<T>(of: &str, field: &str, ty: &str) -> PyResult<T> {
    let message = format!("cannot pickle {of}: its field `{field}` holds {ty}");
    Err(PyTypeError::new_err(message))
}

/// The error for fields that this version of a class does not have.
pub fn changed(of: &str, was: &str, now: &str) -> PyErr {
    let message = format!("this {of} was pickled with the fields ({was}), and now it has ({now})");
    PyTypeError::new_err(message)
}
