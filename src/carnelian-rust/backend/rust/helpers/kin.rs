//! The handle that may lead to an object of any kind of a class.

use crate::form::rust::{Module, Pointers};

/// The handles that may lead to any kind of a class, and the cells of their objects.
pub fn kin(module: &Module) -> String {
    let mut text = String::new();
    let members = || module.structs.iter().filter(|one| !one.families.is_empty());
    if members().any(|one| !one.owns_parts) {
        text += "/// The cell of an object.\npub type Slot<T> = std::cell::RefCell<T>;\n\n";
    }
    if members().any(|one| one.owns_parts) {
        text += "/// The cell of an object, with the names for its parts.\n";
        text += "pub type SlotOwn<T> = carnelian_std::own::Root<T>;\n\n";
    }

    if module.structs.iter().any(|one| one.is_open) {
        text += match module.pointers {
            Pointers::Plain => {
                "/// A pointer to an object.\npub type Counted<K> = std::rc::Rc<K>;\n\n"
            }
            _ => COUNTED,
        };
        text += KIN;
    }
    text
}

/// The pointer that Python has, too, in a crate that is built for it.
const COUNTED: &str = "\
/// A pointer to an object.
#[cfg(feature = \"python\")]
pub type Counted<K> = carnelian_std::shared::python::Pointer<K>;
/// A pointer to an object.
#[cfg(not(feature = \"python\"))]
pub type Counted<K> = std::rc::Rc<K>;
/// What says that such a pointer goes to another thread.
#[cfg(feature = \"python\")]
pub use carnelian_std::shared::python::{Content, Crosses};
/// A cell of any thing, as no pointer goes to another thread.
#[cfg(not(feature = \"python\"))]
pub trait Crosses {}
#[cfg(not(feature = \"python\"))]
impl<C: ?Sized> Crosses for C {}
/// What is in a cell, which nobody asks for here.
///
/// # Safety
///
/// There is nothing to keep.
#[cfg(not(feature = \"python\"))]
pub unsafe trait Content { type Inner: ?Sized; }

";

/// A handle that knows its object only by what every kind of a class can do.
const KIN: &str = "\
/// A handle to an object of a class or of one below it.
pub struct Kin<K: ?Sized, T>(pub(super) Counted<K>, std::marker::PhantomData<fn() -> T>);

#[allow(dead_code)]
impl<K: ?Sized, T> Kin<K, T> {
    /// The handle for a pointer.
    pub fn __crn_of(counted: std::rc::Rc<K>) -> Self {
        Self(carnelian_std::own::kin::Handle::wrap(counted), std::marker::PhantomData)
    }

    /// Another pointer to the object, to ask it.
    pub fn __crn_counted(&self) -> std::rc::Rc<K> {
        carnelian_std::own::kin::Handle::counted(&self.0)
    }
}

#[allow(dead_code)]
impl<K: ?Sized + carnelian_std::own::kin::Within<T>, T> Kin<K, T> {
    /// What the object has as one of this class, to look at it.
    pub fn borrow(&self) -> carnelian_std::own::Looking<'_, T> {
        carnelian_std::own::kin::Handle::looking(&self.0)
    }

    /// The same, to change it.
    pub fn borrow_mut(&self) -> carnelian_std::own::Changing<'_, T> {
        carnelian_std::own::kin::Handle::changing(&self.0)
    }
}

impl<K: ?Sized, T> Clone for Kin<K, T> {
    /// Another handle to the same object.
    fn clone(&self) -> Self { Self(self.0.clone(), std::marker::PhantomData) }
}

impl<K: ?Sized + carnelian_std::own::kin::Within<T>, T: std::fmt::Debug> std::fmt::Debug for Kin<K, T> {
    /// Show what the object has as one of this class.
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&*self.borrow(), out)
    }
}

impl<K: ?Sized + carnelian_std::own::kin::Within<T> + 'static, T: 'static> carnelian_std::own::At<T>
    for Kin<K, T>
{
    /// The data to read.
    fn borrow(&self) -> carnelian_std::own::Looking<'_, T> { self.borrow() }

    /// The data to change.
    fn borrow_mut(&self) -> carnelian_std::own::Changing<'_, T> { self.borrow_mut() }

    /// The position of this object.
    fn trail(&self) -> Option<carnelian_std::own::Trail<'_>> {
        carnelian_std::own::kin::Handle::way::<T>(&self.0)
    }

    /// This handle, as the object may be of a class below.
    fn whole(&self) -> Option<&dyn std::any::Any> { Some(self) }
}
";
