//! One handle definition per kind of storage used by this file's classes.

use crate::backend::rust::helpers::kin::kin;
use crate::form::rust::{Module, Struct};

/// The name shared by handles to data with the same storage.
pub fn name(one: &Struct) -> &'static str {
    if one.owns_parts {
        "OwnRef"
    } else {
        "Ref"
    }
}

/// The public names for handles, with the implementations used by these classes.
pub fn definitions(module: &Module) -> Vec<String> {
    let mut out = Vec::new();
    if module.structs.iter().any(|one| !one.families.is_empty()) {
        out.push(kin(module));
    }

    for own in [false, true] {
        let classes = module.structs.iter().filter(|c| c.is_shared && c.owns_parts == own);
        let Some(first) = classes.clone().next() else { continue };
        let at = own || classes.clone().any(|one| module.needs.places(&one.written));
        let derives = |name: &str| classes.clone().any(|c| c.can.iter().any(|a| a == name));
        let text = |source: &str| {
            let prefix = if own { "own::" } else { "" };
            source.replace("{Ref}", name(first)).replace("{storage}", prefix)
        };

        if own {
            out.push("use carnelian_std::own::At as _;\n".to_owned());
        }
        out.push(text(REFERENCE));
        if module.needs.owns_objects {
            out.push(text(POINTER));
        }

        if at {
            out.push(text(PLACE));
            if !module.needs.cells.is_empty() {
                out.push(text(CELL));
            }
        }
        if module.needs.copies_deeply {
            out.push(text(APART));
        }

        if derives("serde::Serialize") {
            out.push(text(SERIALIZE));
        }
        if derives("serde::Deserialize") {
            out.push(text(DESERIALIZE));
        }
        if derives("clap::Parser") {
            out.push(text(PARSER));
        }
    }
    out
}

/// A cell that already has a shared pointer lends the pointer itself.
const CELL: &str = "\
impl<T> carnelian_std::own::Cell<T> for {Ref}<T> {
    fn from_data(value: T) -> Self { Self::from(value) }
    fn read_cell(&self) -> impl std::ops::Deref<Target = T> { self.0.borrow() }
    fn write_cell(&mut self) -> impl std::ops::DerefMut<Target = T> { self.0.borrow_mut() }
    fn see(&self) -> impl carnelian_std::own::At<T> { self }
    fn edit(&mut self) -> impl carnelian_std::own::At<T> { &*self }
}
";

/// Shared access, construction, comparison and display for one kind of handle.
const REFERENCE: &str = "\
/// A handle to an object shared by all its names.
#[derive(Eq, Default)]
pub struct {Ref}<T>(pub(super) {storage}Shared<T>);

impl<T> Clone for {Ref}<T> {
    /// Another handle to the same object.
    fn clone(&self) -> Self { Self(self.0.clone()) }
}

impl<T: PartialEq> PartialEq for {Ref}<T> {
    /// An object always matches itself in a collection.
    fn eq(&self, other: &Self) -> bool {
        {storage}place(&self.0) == {storage}place(&other.0) || self.0 == other.0
    }
}

impl<T> std::ops::Deref for {Ref}<T> {
    type Target = {storage}Shared<T>;
    /// The pointer to this object.
    fn deref(&self) -> &Self::Target { &self.0 }
}

impl<T> From<T> for {Ref}<T> {
    /// Give the data its first handle.
    fn from(data: T) -> Self { Self({storage}shared(data)) }
}

impl<T: std::fmt::Debug> std::fmt::Debug for {Ref}<T> {
    /// Show the data behind the handle.
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&*self.0.borrow(), out)
    }
}
";

/// How a handle gives back its pointer when moving the object out of it.
const POINTER: &str = "\
impl<T> From<{Ref}<T>> for {storage}Shared<T> {
    /// The shared pointer without the handle.
    fn from(object: {Ref}<T>) -> Self { object.0 }
}
";

/// How an object inside an owning container is viewed or changed.
const PLACE: &str = "\
impl<T> carnelian_std::own::At<T> for {Ref}<T> {
    /// The data to read.
    fn borrow(&self) -> carnelian_std::own::Looking<'_, T> {
        carnelian_std::own::At::borrow(&self.0)
    }

    /// The data to change.
    fn borrow_mut(&self) -> carnelian_std::own::Changing<'_, T> {
        carnelian_std::own::At::borrow_mut(&self.0)
    }

    /// The position of this object.
    fn trail(&self) -> Option<carnelian_std::own::Trail<'_>> {
        carnelian_std::own::At::trail(&self.0)
    }
}
";

/// The copy of an object is one object, whatever number of handles lead to it.
const APART: &str = "\
impl<T: carnelian_std::Apart> carnelian_std::Apart for {Ref}<T> {
    const GOES_ROUND: bool = T::GOES_ROUND;

    /// A handle to the copy, which other handles may have by now.
    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self { copies.pointer(self) }
}

impl<T: carnelian_std::Apart> carnelian_std::Pointer for {Ref}<T> {
    type Inside = T;

    /// A handle to a new object.
    fn begun(data: T) -> Self { Self::from(data) }

    /// The number of handles.
    fn names(&self) -> usize { carnelian_std::Pointer::names(&self.0) }

    /// Look at the data.
    fn look<R>(&self, with: impl FnOnce(&T) -> R) -> R {
        carnelian_std::Pointer::look(&self.0, with)
    }

    /// Change the data.
    fn change(&self, with: impl FnOnce(&mut T)) {
        carnelian_std::Pointer::change(&self.0, with)
    }
}
";

/// The data supplies the fields to serialize.
const SERIALIZE: &str = "\
impl<T: serde::Serialize> serde::Serialize for {Ref}<T> {
    /// Write the data behind this handle.
    fn serialize<S: serde::Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        self.0.borrow().serialize(out)
    }
}
";

/// Each deserialized record gets its own handle.
const DESERIALIZE: &str = "\
impl<'de, T: serde::Deserialize<'de>> serde::Deserialize<'de> for {Ref}<T> {
    /// Read a new object.
    fn deserialize<D: serde::Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        T::deserialize(input).map(Self::from)
    }
}
";

/// The handle accepts the same commands as the data.
const PARSER: &str = "\
impl<T: clap::Parser> clap::Parser for {Ref}<T> {}

impl<T: clap::Parser> clap::CommandFactory for {Ref}<T> {
    /// The command described by the data.
    fn command() -> clap::Command { T::command() }
    /// The command that updates the data.
    fn command_for_update() -> clap::Command { T::command_for_update() }
}

impl<T: clap::Parser> clap::FromArgMatches for {Ref}<T> {
    /// Wrap the parsed arguments.
    fn from_arg_matches(args: &clap::ArgMatches) -> Result<Self, clap::Error> {
        T::from_arg_matches(args).map(Self::from)
    }

    /// Apply the arguments to the shared data.
    fn update_from_arg_matches(&mut self, args: &clap::ArgMatches) -> Result<(), clap::Error> {
        self.0.borrow_mut().update_from_arg_matches(args)
    }
}
";
