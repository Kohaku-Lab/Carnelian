//! What an object answers when its class is not known, and the questions about it.

use std::any::{Any, TypeId};
use std::rc::Rc;

use crate::own::at::At;
use crate::{Copies, CsvWriter, JsonWriter};

/// The data of a class in a family, which says what its objects answer. `kind!` writes this.
pub trait Class: Sized + 'static {
    /// The handle for the objects of this class alone.
    type Exact: Exact<Data = Self>;

    /// The name of the class.
    const NAME: &'static str;

    /// Whether this is the class with that data, or one below it.
    fn is(class: TypeId) -> bool;

    /// Fills an `Option` of a handle, if there is one of that type for the object.
    fn give(one: Self::Exact, into: &mut dyn Any);

    /// Whether the object says that the other one is equal to it.
    fn equals(_one: Self::Exact, _other: Rc<dyn Member>) -> bool {
        unreachable!("nobody compares these")
    }

    /// Adds the object to a text.
    fn write(_one: Self::Exact, _out: &mut String) {
        unreachable!("nobody shows these")
    }

    /// The copy of the object, with everything in it.
    fn copy(_one: Self::Exact, _copies: &mut Copies) -> Self::Exact {
        unreachable!("nobody copies these")
    }

    /// Writes the object as JSON.
    fn json(_one: Self::Exact, _out: &mut JsonWriter) {
        unreachable!("nobody writes these")
    }

    /// Writes the object as a row with these columns.
    fn row(_one: Self::Exact, _columns: &[&str], _out: &mut CsvWriter) {
        unreachable!("nobody writes these")
    }

    /// Takes out what leads to more of the family.
    fn links(&mut self, _out: &mut Vec<Rc<dyn Member>>) {}
}

/// The cell of an object, for whoever does not know its class.
pub trait Member: 'static {
    /// The cell itself.
    fn member(self: Rc<Self>) -> Rc<dyn Member>;

    /// The data of the class that the object has.
    fn class(&self) -> TypeId;

    /// Whether the object is of the class with this data, or of one below it.
    fn is(&self, class: TypeId) -> bool;

    /// The name of its class.
    fn name(&self) -> &'static str;

    /// The same as for [`Class`], and so are those below.
    fn give(self: Rc<Self>, into: &mut dyn Any);

    /// Whether the other one is equal to it.
    fn equals(self: Rc<Self>, other: Rc<dyn Member>) -> bool;

    /// Adds it to a text.
    fn write(self: Rc<Self>, out: &mut String);

    /// Its copy.
    fn copy(self: Rc<Self>, copies: &mut Copies) -> Rc<dyn Member>;

    /// Writes it as JSON.
    fn json(self: Rc<Self>, out: &mut JsonWriter);

    /// Writes it as a row.
    fn row(self: Rc<Self>, columns: &[&str], out: &mut CsvWriter);

    /// Takes out what leads to more of the family, if nobody else has the object.
    fn links(self: Rc<Self>, out: &mut Vec<Rc<dyn Member>>);
}

/// A handle to an object of a family. `Data` is that of the class which the handle names.
pub trait Handled: Clone {
    /// The data of that class.
    type Data: 'static;

    /// The object, whatever its class is.
    fn member(&self) -> Rc<dyn Member>;

    /// The same, without this handle.
    fn into_member(self) -> Rc<dyn Member>;

    /// Where the object is.
    fn place(&self) -> *const ();
}

impl<H: Handled> Handled for &H {
    type Data = H::Data;

    fn member(&self) -> Rc<dyn Member> {
        (**self).member()
    }

    fn into_member(self) -> Rc<dyn Member> {
        (*self).member()
    }

    fn place(&self) -> *const () {
        (**self).place()
    }
}

/// A handle for the objects of one class alone.
pub trait Exact: Handled + 'static {
    /// The cell of such an object.
    type Cell;

    /// The handle for a cell.
    fn of_cell(cell: Rc<Self::Cell>) -> Self;

    /// The cell of a handle.
    fn into_cell(self) -> Rc<Self::Cell>;
}

/// A handle that asks the object for what its class does.
pub trait Asks {
    /// What every kind of the class does.
    type Kind: ?Sized;

    /// The object, to ask it.
    fn ask(&self) -> Rc<Self::Kind>;
}

/// The same for a handle that can be made of what it asks.
pub trait Opened: Asks {
    /// The handle for a cell.
    fn opened(cell: Rc<Self::Kind>) -> Self;
}

impl<H: Asks> Asks for &H {
    type Kind = H::Kind;

    fn ask(&self) -> Rc<H::Kind> {
        (**self).ask()
    }
}

/// A handle whose class says when two of its objects are equal that may stand anywhere. `family!` writes this.
pub trait Anywhere: Handled + 'static {
    /// What `==` gives for them.
    fn same_at(one: &dyn At<Self::Data>, other: &dyn At<Self::Data>) -> bool;
}

/// The object, to ask it for what its class does.
pub fn ask<H: Asks>(one: H) -> Rc<H::Kind> {
    one.ask()
}

/// The same object by the handle `T`, if it is of that class. If this was the only handle, `T` is that then.
pub fn of<T: 'static>(one: impl Handled) -> Option<T> {
    let mut found: Option<T> = None;
    one.into_member().give(&mut found);
    found
}

/// Whether the object is of the class that the handle `H` is for, or of one below it.
pub fn is<H: Handled>(one: impl Handled) -> bool {
    one.member().is(TypeId::of::<H::Data>())
}

/// The object by the handle for its very class, or the name of the class that it has instead.
pub fn exact<E: Exact>(one: impl Handled) -> Result<E, &'static str> {
    let name = name(&one);
    of(one).ok_or(name)
}

/// The name of the class that the object has.
pub fn name(one: impl Handled) -> &'static str {
    one.member().name()
}

/// Where the object is.
pub fn place(one: impl Handled) -> *const () {
    one.place()
}

/// The handle that a thing is reached by, unless it stands right in something else.
pub fn at<H: Handled + 'static>(one: &dyn At<H::Data>) -> Option<&H> {
    one.whole()?.downcast_ref()
}

/// What `==` gives for two objects. If the second one is of a class below that of the first, it is asked first.
pub fn equal(one: impl Handled, other: impl Handled) -> bool {
    let (one, other) = (one.member(), other.member());
    match other.class() != one.class() && other.is(one.class()) {
        true => other.equals(one),
        false => one.equals(other),
    }
}

/// The same for two that may stand anywhere.
pub fn same_at<H: Anywhere>(one: &dyn At<H::Data>, other: &dyn At<H::Data>) -> bool {
    H::same_at(one, other)
}

/// Lets go of what an object leads to, one after the other, so that a long chain needs no more of the stack.
pub fn release<H: Handled>(links: impl IntoIterator<Item = Option<H>>) {
    let mut work: Vec<_> = links.into_iter().flatten().map(Handled::into_member).collect();
    while let Some(one) = work.pop() {
        one.links(&mut work);
    }
}
