//! What the dict of an object does with its entries, whatever types they are of.

use std::any::Any;
use std::marker::PhantomData;

use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::own::at::At;
use crate::own::handed::parts::{live, stand_in, Key, Part, Runs};
use crate::own::handed::{Fixed, Hands, Held};
use crate::own::moving;
use crate::own::parts::Entry;
use crate::own::python::Shared;
use crate::Dict;

/// What can be done with the entries.
pub(super) trait Table: Send + Sync {
    /// What it stands for, as a `Held`.
    fn held(&self) -> &dyn Any;

    /// The number of entries.
    fn len(&self) -> PyResult<usize>;

    /// Copies of the keys, in their order.
    fn keys(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>>;

    /// The value under a key, as it stands there.
    fn get(&self, key: &Bound<'_, PyAny>) -> PyResult<Option<Py<PyAny>>>;

    /// Puts a value under a key.
    fn set(&self, key: &Bound<'_, PyAny>, value: &Bound<'_, PyAny>) -> PyResult<()>;

    /// Puts all entries of another dict there, or none.
    fn update(&self, all: &Bound<'_, PyAny>) -> PyResult<()>;

    /// Drops an entry, and tells whether there was one.
    fn remove(&self, key: &Bound<'_, PyAny>) -> PyResult<bool>;

    /// Takes a value out for Python.
    fn pop(&self, key: &Bound<'_, PyAny>) -> PyResult<Option<Py<PyAny>>>;

    /// Drops all entries.
    fn clear(&self) -> PyResult<()>;
}

/// The dict of an object, with entries of one kind.
pub(super) struct TableOf<K: Key<B>, V: Part<B>, B: Runs> {
    held: Held<Shared<Dict<K, V>>>,
    binding: PhantomData<fn() -> B>,
}

impl<K: Key<B>, V: Part<B>, B: Runs> TableOf<K, V, B> {
    /// The dict that an object of Python stands for.
    pub(super) fn new(held: Held<Shared<Dict<K, V>>>) -> Self {
        Self { held, binding: PhantomData }
    }

    /// The dict now.
    fn now(&self) -> PyResult<Fixed<Shared<Dict<K, V>>>> {
        live(&self.held)
    }

    /// Puts converted entries there, all or none.
    fn put(&self, py: Python<'_>, mut all: Vec<(K, V::Given)>) -> PyResult<()> {
        let dict = self.now()?;
        let mut hands = Hands::into(&dict);
        all.iter_mut().try_for_each(|(_, one)| V::ask(py, one, &mut hands))?;
        let keys = all.iter().map(|(key, _)| key);
        let mut inside = B::run(|| moving::keys(&dict, keys, "a new value"))?;

        let mut old = Vec::new();
        for (key, one) in &mut all {
            old.push(inside.insert(key.clone(), V::take(one, &hands, "a dict")));
        }
        drop(inside);
        if !V::IS_VALUE {
            stand_in::<K, V, B>(all, &self.held);
        }
        drop(old);
        Ok(())
    }

    /// Takes a value out.
    fn out(&self, key: &Bound<'_, PyAny>, what: &str) -> PyResult<Option<V>> {
        let key = K::read(key)?;
        let dict = self.now()?;
        B::run(|| moving::key(&dict, &key, what).remove(&key))
    }
}

impl<K: Key<B>, V: Part<B>, B: Runs> Table for TableOf<K, V, B> {
    fn held(&self) -> &dyn Any {
        &self.held
    }

    fn len(&self) -> PyResult<usize> {
        let dict = self.now()?;
        B::run(|| dict.borrow().len())
    }

    fn keys(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        let dict = self.now()?;
        let keys: Vec<K> = B::run(|| dict.borrow().keys().cloned().collect())?;
        keys.iter().map(|key| key.write(py)).collect()
    }

    fn get(&self, key: &Bound<'_, PyAny>) -> PyResult<Option<Py<PyAny>>> {
        let py = key.py();
        let key = K::read(key)?;
        let dict = self.now()?;
        if !B::run(|| dict.borrow().get(&key).is_some())? {
            return Ok(None);
        }
        V::shown(py, B::run(|| Entry::new(dict, key, "python"))?).map(Some)
    }

    fn set(&self, key: &Bound<'_, PyAny>, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let (name, new) = (K::read(key)?, V::convert(value)?);
        let dict = self.now()?;
        let is_there = B::run(|| {
            let has = dict.borrow().get(&name).is_some();
            has && V::is_there(&new, &Entry::new(&dict, name.clone(), "python"))
        })?;
        if is_there {
            return Ok(());
        }
        self.put(key.py(), vec![(name, new)])
    }

    fn update(&self, all: &Bound<'_, PyAny>) -> PyResult<()> {
        let dict = PyDict::new(all.py());
        dict.call_method1("update", (all,))?;
        let entries = dict.iter().map(|(key, one)| Ok((K::read(&key)?, V::convert(&one)?)));
        let entries: Vec<_> = entries.collect::<PyResult<_>>()?;
        self.put(all.py(), entries)
    }

    fn remove(&self, key: &Bound<'_, PyAny>) -> PyResult<bool> {
        self.out(key, "del").map(|one| one.is_some())
    }

    fn pop(&self, key: &Bound<'_, PyAny>) -> PyResult<Option<Py<PyAny>>> {
        self.out(key, "pop()")?.map(|one| one.alone(key.py())).transpose()
    }

    fn clear(&self) -> PyResult<()> {
        let dict = self.now()?;
        let old = B::run(|| std::mem::take(&mut *moving::anything(&dict, "clear()")))?;
        drop(old);
        Ok(())
    }
}
