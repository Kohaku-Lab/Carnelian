//! The handle that may lead to an object of any kind of a class.

use crate::form::rust::{Helper, Module, Pointers};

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

    if members().next().is_some() {
        text += match module.pointers {
            Pointers::Plain => PLAIN,
            _ => COUNTED,
        };

        let kinds = [("Ref of Slot", false), ("OwnRef of SlotOwn", true)];
        let kinds = kinds.iter().filter(|(_, own)| members().any(|one| one.owns_parts == *own));
        let kinds: Vec<_> = kinds.map(|(text, _)| *text).collect();
        text += &format!("carnelian_std::handles!({});\n", kinds.join(", "));

        if module.helpers.contains(&Helper::Repr) {
            text += SHOWN;
        }
    }
    text
}

/// The pointer of one thread.
const PLAIN: &str = "/// A pointer to an object.\npub type Counted<K> = std::rc::Rc<K>;\n\n";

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
///
/// # Safety
///
/// There is nothing to keep.
#[cfg(not(feature = \"python\"))]
pub unsafe trait Crosses {}
#[cfg(not(feature = \"python\"))]
unsafe impl<C: ?Sized> Crosses for C {}
/// What is in a cell, which nobody asks for here.
///
/// # Safety
///
/// There is nothing to keep.
#[cfg(not(feature = \"python\"))]
pub unsafe trait Content { type Inner: ?Sized; }

";

/// How the object behind any handle is written as text.
const SHOWN: &str = "
impl<K: ?Sized + kin::Member, T: 'static> Repr for Kin<K, T> {
    fn write(&self, out: &mut String) { kin::Handled::member(self).write(out); }
}
";
