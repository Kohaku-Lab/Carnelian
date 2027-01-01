//! What a module holds.

mod asks;
mod causes;
mod fields;
mod functions;
mod needs;
mod rounds;

pub use asks::{Ask, Asks, Lacking};
pub use causes::{Causes, Raised};
pub use functions::{Default, Function, Param};

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::program::{CopiedSpan, Expr, Variable};
use crate::source::{SourceFile, Span};
use crate::stdlib::Direction;
use crate::types::{ClassName, Type, TypeParam};

pub use needs::{handed, placed, CellView, Moved, MovedAt, Needs, Views};

/// A method that gives, keeps or moves more than the one above it says.
#[derive(Clone, Debug, PartialEq)]
pub struct More {
    /// Its name, with that of its class.
    pub name: String,
    /// Whether it gives more.
    pub gives: bool,
    pub span: Span,
}

/// The standard library modules reachable from a file, each with its source.
pub type Library = BTreeMap<String, Arc<(Program, SourceFile)>>;

/// A whole module.
#[derive(Clone, Debug, Default)]
pub struct Program {
    /// The text that says what it is for.
    pub doc: Option<String>,
    /// The types of crates that have a name here, with the path of each.
    pub imports: BTreeMap<String, String>,
    pub library: Library,
    /// Native slice inputs by Python export.
    pub buffers: BTreeMap<String, super::Buffers>,
    /// Classes and enums of other files, named with their module paths.
    pub others: Vec<Class>,
    pub other_enums: Vec<Enum>,
    /// Errors of imported functions, including the variant names chosen in their own file.
    pub raised: BTreeMap<String, Raised>,
    /// The additional errors of a cooperative cancellation, by callee.
    pub cleanup: BTreeMap<String, std::collections::BTreeSet<String>>,
    pub causes: Causes,
    /// Slots whose stored callbacks are made for a crate that can run them off-thread.
    pub threaded: BTreeMap<String, BTreeSet<usize>>,
    pub thread_bounds: BTreeSet<String>,
    /// Named HTTP handlers with an owned Rust entry point.
    pub handlers: BTreeMap<String, String>,
    /// Private versions of functions returning those callbacks.
    pub threaded_makers: BTreeMap<String, String>,
    /// The places of the parameters that stay with the caller, by the names of the functions.
    pub lends: BTreeMap<String, BTreeSet<usize>>,
    /// How each borrowed collection uses its cells.
    pub views: Views,
    /// What the functions move of the things that stand right in what they get.
    pub moved: BTreeMap<String, MovedAt>,
    /// The traits of other files that methods belong to, by the names of the type and the method.
    pub brought: BTreeMap<(String, String), String>,
    /// Distinct scalars with the types of their values.
    pub distinct: Vec<(String, Type)>,
    /// The names given to each union in this file.
    pub union_names: BTreeMap<String, Vec<String>>,
    /// Each error set in a callback signature and its local type name.
    pub callback_errors: BTreeMap<Vec<String>, (String, Span)>,
    /// The methods that do more with what they get than the one above says, which is in another file.
    pub more: Vec<More>,
    /// The classes in whose place the project has objects of others. Nobody knows it before every file was checked.
    pub parents: BTreeSet<String>,
    /// The classes that others have as the one above them, whether or not an object of these ever stands for one.
    pub extended: BTreeSet<String>,
    /// The classes, enums and traits of which some object cannot be copied, as it has a function in it.
    pub uncopied: BTreeSet<String>,
    /// Those that have a class with parts in their family, so that all pointers to it know names for parts.
    pub rooted: BTreeSet<String>,
    /// The classes with one below them whose objects stay on one thread.
    pub staying: BTreeSet<String>,
    pub records: BTreeSet<(String, Direction)>,
    pub shown: BTreeSet<String>,
    /// What it asks of objects that may be of a class below.
    pub asks: Asks,
    /// The types used for `T: Shown` at call sites.
    pub shown_args: BTreeSet<Type>,
    pub needs: Needs,
    /// Whether Serde collections are needed in this project.
    pub serde_collections: bool,
    /// Shifted span ranges for code copied from ancestor classes in other files.
    pub copied: Vec<CopiedSpan>,
    pub consts: Vec<Const>,
    pub traits: Vec<Trait>,
    pub added: Vec<Added>,
    pub classes: Vec<Class>,
    pub enums: Vec<Enum>,
    pub functions: Vec<Function>,
}

impl Program {
    /// Whether a function takes an argument wherever that stands. It only uses it, and one has such a place.
    pub fn takes_anywhere(&self, function: &str, at: usize, ty: &Type) -> bool {
        self.needs.placed.contains(&ty.to_string())
            && self.lends.get(function).is_some_and(|all| all.contains(&at))
    }

    /// Whether an object of this type may be of a class below the one that the type names.
    pub fn has_kinds(&self, ty: &Type) -> bool {
        matches!(ty.bare(), Type::Class(name, _) if self.parents.contains(&name.path))
    }

    /// The classes above another one, the nearest first.
    pub fn above<'a>(&'a self, class: &'a Class) -> impl Iterator<Item = &'a str> {
        let all = || self.classes.iter().chain(&self.others);
        let parent = move |of: &&str| all().find(|one| one.name.path == **of)?.parent.as_deref();
        std::iter::successors(class.parent.as_deref(), parent)
    }

    /// Whether a class is another one or a kind of it.
    pub fn is_below(&self, class: &str, of: &str) -> bool {
        let mut all = self.classes.iter().chain(&self.others);
        let one = all.find(|one| one.name.path == class);
        class == of || one.is_some_and(|one| self.above(one).any(|above| above == of))
    }

    /// The class at the top above another one.
    pub fn top_of(&self, class: &str) -> Option<&ClassName> {
        let find =
            |name: &str| self.classes.iter().chain(&self.others).find(|one| one.name.path == name);
        Some(&find(self.above(find(class)?).last()?)?.name)
    }

    /// Whether the pointers to objects of a class know the names for their parts.
    pub fn is_rooted(&self, class: &Class) -> bool {
        class.owns_parts() || self.rooted.contains(&class.name.path)
    }

    /// Every function and method, to change it.
    pub fn functions_mut(&mut self) -> impl Iterator<Item = &mut Function> {
        let classes = self.classes.iter_mut();
        let classes = classes.flat_map(|one| one.maker.iter_mut().chain(&mut one.methods));
        let traits = self.traits.iter_mut();
        let traits = traits.flat_map(|one| one.needed.iter_mut().chain(&mut one.methods));
        let added = self.added.iter_mut().flat_map(|one| &mut one.methods);
        let enums = self.enums.iter_mut().flat_map(|one| &mut one.methods);
        self.functions.iter_mut().chain(classes).chain(traits).chain(added).chain(enums)
    }

    /// Every function and method, each with the class it belongs to.
    pub fn all_functions(&self) -> impl Iterator<Item = (&Function, Option<&str>)> {
        let methods = self.classes.iter().flat_map(|class| {
            let all = class.maker.iter().chain(&class.methods);
            all.map(|one| (one, Some(class.name.path.as_str())))
        });
        let of_traits = self.traits.iter().flat_map(|one| {
            one.needed.iter().chain(&one.methods).map(|one_of| (one_of, Some(one.name.as_str())))
        });

        let added = self
            .added
            .iter()
            .flat_map(|one| one.methods.iter().map(|method| (method, Some(one.key.as_str()))));
        let of_enums = self
            .enums
            .iter()
            .flat_map(|one| one.methods.iter().map(|method| (method, Some(one.name.as_str()))));

        let free = self.functions.iter().map(|one| (one, None));
        free.chain(methods).chain(of_enums).chain(of_traits).chain(added)
    }
}

/// What a type says itself, where Rust or the language would do it in some way of its own.
#[derive(Clone, Copy, Debug, Default)]
pub struct Says {
    pub equal: bool,
    /// It has a number for a dict to find it by.
    pub hash: bool,
    pub less: bool,
    /// It says what `<=` does, too.
    pub at_most: bool,
    pub text: bool,
    pub repr: bool,
}

/// What a type has to be able to do.
#[derive(Clone, Debug)]
pub struct Trait {
    pub name: String,
    /// The text that says what it is for.
    pub doc: Option<String>,
    /// The methods that a type brings along, without their lines.
    pub needed: Vec<Function>,
    pub methods: Vec<Function>,
    /// Whether a method takes or gives another value of the very type that has it.
    pub has_self: bool,
    /// Where its name stands.
    pub span: Span,
}

/// Methods that a type of the language or of a crate gets.
#[derive(Clone, Debug)]
pub struct Added {
    /// The name under which they are known.
    pub key: String,
    pub ty: Type,
    /// The trait that they are for, if they are for one.
    pub contract: Option<String>,
    pub methods: Vec<Function>,
    /// Where the name of the type stands.
    pub span: Span,
}

/// A value that has a name in the whole file.
#[derive(Clone, Debug)]
pub struct Const {
    pub name: String,
    pub value: Expr,
    pub vars: Vec<Variable>,
    /// Where its name stands.
    pub span: Span,
}

/// An enum with its variants and methods.
#[derive(Clone, Debug, Default)]
pub struct Enum {
    pub name: String,
    /// The text that says what it is for.
    pub doc: Option<String>,
    /// Whether Python may use it.
    pub is_python: bool,
    /// The traits of Rust that it asks for, and those of the program that it has.
    pub derives: Vec<String>,
    pub kept: BTreeSet<String>,
    /// Whether two of them can be compared.
    pub is_equal: bool,
    pub says: Says,
    pub consts: Vec<Const>,
    pub variants: Vec<Variant>,
    pub methods: Vec<Function>,
    /// What a type has to know about its values.
    pub ty: Type,
    /// Where its name stands.
    pub span: Span,
}

/// One of the things that a value of an enum may be.
#[derive(Clone, Debug)]
pub struct Variant {
    pub name: String,
    pub parts: Vec<Param>,
    /// Where its name stands.
    pub span: Span,
}

/// A class with its fields and methods.
#[derive(Clone, Debug)]
pub struct Class {
    pub name: Arc<ClassName>,
    /// The text that says what it is for.
    pub doc: Option<String>,
    /// Whether it can be raised.
    pub is_error: bool,
    /// Whether Python may use it.
    pub is_python: bool,
    /// Whether others of Python run while one of its methods does, if the program says that.
    pub releases: Option<bool>,
    /// The types that it leaves open.
    pub generics: Vec<TypeParam>,
    /// The traits of Rust that it asks for, and those of the program that it has.
    pub derives: Vec<String>,
    pub kept: BTreeSet<String>,
    /// The class that it is a kind of.
    pub parent: Option<String>,
    pub consts: Vec<Const>,
    pub fields: Vec<Param>,
    /// What makes one, if the class says that itself.
    pub maker: Option<Function>,
    /// Whether two of them can be compared.
    pub is_equal: bool,
    pub says: Says,
    pub methods: Vec<Function>,
    /// Where its name stands.
    pub span: Span,
}

/// Whether other modules may use what has this name.
pub fn is_public(name: &str) -> bool {
    !name.starts_with('_')
}
