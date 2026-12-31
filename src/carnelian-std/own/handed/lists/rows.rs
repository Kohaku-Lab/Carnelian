//! What the list of an object does with its items, whatever type they are of.

use std::any::Any;
use std::marker::PhantomData;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::own::at::At;
use crate::own::handed::lists::OwnList;
use crate::own::handed::parts::{live, stand, Given, Part, Runs};
use crate::own::handed::{Fixed, Hands, Held};
use crate::own::moving;
use crate::own::parts::Item;
use crate::own::python::Shared;
use crate::shared::python::Shared as Alone;

/// The order that items get, as the places where they are now, for so many of them.
type Order<'a> = &'a mut dyn FnMut(usize) -> PyResult<Vec<usize>>;

/// What can be done with the items. Each `usize` was counted from the front.
pub(super) trait Rows: Send + Sync {
    /// What it stands for, as a `Held`.
    fn held(&self) -> &dyn Any;

    /// The number of items.
    fn len(&self) -> PyResult<usize>;

    /// An item, as it stands there.
    fn get(&self, py: Python<'_>, at: usize) -> PyResult<Py<PyAny>>;

    /// Puts another one where an item is. The place counts once the value is converted.
    fn set(&self, list: &OwnList, at: isize, value: &Bound<'_, PyAny>) -> PyResult<()>;

    /// Puts one before the item `at`, or behind all of them.
    fn insert(&self, at: Option<isize>, value: &Bound<'_, PyAny>) -> PyResult<()>;

    /// Puts several behind the others, or none.
    fn extend(&self, values: &Bound<'_, PyAny>) -> PyResult<()>;

    /// Takes an item out, for whoever calls this to drop.
    fn remove(&self, at: usize, what: &str) -> PyResult<Box<dyn Any>>;

    /// Takes an item out for Python.
    fn pop(&self, py: Python<'_>, at: usize) -> PyResult<Py<PyAny>>;

    /// Drops all items.
    fn clear(&self) -> PyResult<()>;

    /// Puts the items into another order.
    fn order(&self, order: Order<'_>, what: &str) -> PyResult<()>;
}

/// The list of an object, with items of one type.
pub(super) struct RowOf<T: Part<B>, B: Runs> {
    held: Held<Shared<Vec<T>>>,
    binding: PhantomData<fn() -> B>,
}

impl<T: Part<B>, B: Runs> RowOf<T, B> {
    /// The list that an object of Python stands for.
    pub(super) fn new(held: Held<Shared<Vec<T>>>) -> Self {
        Self { held, binding: PhantomData }
    }

    /// The list now.
    fn now(&self) -> PyResult<Fixed<Shared<Vec<T>>>> {
        live(&self.held)
    }

    /// Takes an item out.
    fn out(&self, at: usize, what: &str) -> PyResult<T> {
        let list = self.now()?;
        B::run(|| moving::from_item(&list, at as i64, what).remove(at))
    }
}

impl<T: Part<B>, B: Runs> Rows for RowOf<T, B> {
    fn held(&self) -> &dyn Any {
        &self.held
    }

    fn len(&self) -> PyResult<usize> {
        let list = self.now()?;
        B::run(|| list.borrow().len())
    }

    fn get(&self, py: Python<'_>, at: usize) -> PyResult<Py<PyAny>> {
        let list = self.now()?;
        T::shown(py, B::run(|| Item::new(list, at as i64, "python"))?)
    }

    fn set(&self, own: &OwnList, at: isize, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let mut new = T::convert(value)?;
        let (list, at) = (self.now()?, own.place(at)?);
        if B::run(|| T::is_there(&new, &Item::new(&list, at as i64, "python")))? {
            return Ok(());
        }

        let mut hands = Hands::into(&list);
        T::ask(value.py(), &mut new, &mut hands)?;
        let mut items = B::run(|| moving::items(&list, &[at as i64], "a new item"))?;

        let old = std::mem::replace(&mut items[at], T::take(&mut new, &hands, "a list"));
        drop(items);
        stand::<T, B>(vec![new], &self.held, at);
        drop(old);
        Ok(())
    }

    fn insert(&self, at: Option<isize>, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let mut new = T::convert(value)?;
        let (list, len) = (self.now()?, self.len()?);
        let at = at.map_or(len, |at| {
            let at = if at < 0 { at + len as isize } else { at };
            at.clamp(0, len as isize) as usize
        });

        let mut hands = Hands::into(&list);
        T::ask(value.py(), &mut new, &mut hands)?;
        let mut items = B::run(|| moving::from_item(&list, at as i64, "insert()"))?;

        items.insert(at, T::take(&mut new, &hands, "a list"));
        drop(items);
        stand::<T, B>(vec![new], &self.held, at);
        Ok(())
    }

    fn extend(&self, values: &Bound<'_, PyAny>) -> PyResult<()> {
        let mut new = <Vec<T> as Part<B>>::convert(values)?;
        let list = self.now()?;
        let mut hands = Hands::into(&list);
        <Vec<T> as Part<B>>::ask(values.py(), &mut new, &mut hands)?;
        let mut items = B::run(|| list.borrow_mut())?;

        let first = items.len();
        items.extend(<Vec<T> as Part<B>>::take(&mut new, &hands, "a list"));
        drop(items);
        if let Given::Members(all) = new {
            stand::<T, B>(all, &self.held, first);
        }
        Ok(())
    }

    fn remove(&self, at: usize, what: &str) -> PyResult<Box<dyn Any>> {
        self.out(at, what).map(|one| Box::new(one) as Box<dyn Any>)
    }

    fn pop(&self, py: Python<'_>, at: usize) -> PyResult<Py<PyAny>> {
        self.out(at, "pop()")?.alone(py)
    }

    fn clear(&self) -> PyResult<()> {
        let list = self.now()?;
        let old = B::run(|| std::mem::take(&mut *moving::anything(&list, "clear()")))?;
        drop(old);
        Ok(())
    }

    fn order(&self, order: Order<'_>, what: &str) -> PyResult<()> {
        // A name for each item tells whether it still stands there when the order is known.
        let len = self.len()?;
        let mark = |at: usize| -> PyResult<Held<Alone<T>>> {
            let list = self.now()?;
            B::run(|| Held::part(Item::new(list, at as i64, "python")))
        };
        let marks = (0..len).map(mark).collect::<PyResult<Vec<_>>>()?;
        let places = order(len)?;

        let is_same = self.len()? == len && marks.iter().all(|one| one.fixed().is_ok());
        if !is_same || places.len() != len {
            return Err(PyValueError::new_err("list modified during sort"));
        }
        drop(marks);

        let list = self.now()?;
        let mut items = B::run(|| moving::anything(&list, what))?;
        let mut old: Vec<Option<T>> = std::mem::take(&mut *items).into_iter().map(Some).collect();
        items.extend(places.into_iter().filter_map(|at| old[at].take()));
        Ok(())
    }
}
