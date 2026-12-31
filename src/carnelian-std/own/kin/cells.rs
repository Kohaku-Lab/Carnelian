//! The cells of objects, which answer by the class of their data.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::rc::Rc;

use crate::own::kin::{Class, Exact, Member};
use crate::own::root::Root;
use crate::{Copies, CsvWriter, JsonWriter};

/// A cell that can give away what is in it.
trait Alone<T> {
    /// The data, if nobody else has the cell.
    fn alone(self: Rc<Self>) -> Option<T>;
}

impl<T> Alone<T> for RefCell<T> {
    fn alone(self: Rc<Self>) -> Option<T> {
        Rc::try_unwrap(self).ok().map(RefCell::into_inner)
    }
}

impl<T: 'static> Alone<T> for Root<T> {
    fn alone(self: Rc<Self>) -> Option<T> {
        crate::own::pointers::plain::alone(self)
    }
}

/// Lets a cell answer by the class of its data.
macro_rules! member {
    ($cell:ident) => {
        impl<T: Class<Exact = E>, E: Exact<Data = T, Cell = Self>> Member for $cell<T> {
            fn member(self: Rc<Self>) -> Rc<dyn Member> {
                self
            }

            fn class(&self) -> TypeId {
                TypeId::of::<T>()
            }

            fn is(&self, class: TypeId) -> bool {
                T::is(class)
            }

            fn name(&self) -> &'static str {
                T::NAME
            }

            fn give(self: Rc<Self>, into: &mut dyn Any) {
                T::give(T::Exact::of_cell(self), into);
            }

            fn equals(self: Rc<Self>, other: Rc<dyn Member>) -> bool {
                T::equals(T::Exact::of_cell(self), other)
            }

            fn write(self: Rc<Self>, out: &mut String) {
                T::write(T::Exact::of_cell(self), out);
            }

            fn copy(self: Rc<Self>, copies: &mut Copies) -> Rc<dyn Member> {
                T::copy(T::Exact::of_cell(self), copies).into_cell()
            }

            fn json(self: Rc<Self>, out: &mut JsonWriter) {
                T::json(T::Exact::of_cell(self), out);
            }

            fn row(self: Rc<Self>, columns: &[&str], out: &mut CsvWriter) {
                T::row(T::Exact::of_cell(self), columns, out);
            }

            fn links(self: Rc<Self>, out: &mut Vec<Rc<dyn Member>>) {
                if let Some(mut data) = Alone::alone(self) {
                    T::links(&mut data, out);
                }
            }
        }
    };
}
member!(RefCell);
member!(Root);
