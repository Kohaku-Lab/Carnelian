//! What a crate offers, in the words of the language.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::imports::rustdoc;
use crate::imports::shapes::Shape;
use crate::imports::summary;
use crate::imports::Json;

/// The crates that a program takes names from, each by its name.
pub type Apis = BTreeMap<String, Result<Api, Missing>>;

/// The name of what Rust brings along.
pub const STANDARD: &str = "std";

/// A Rust failure with no error object, as in `Result<T, ()>`.
pub const UNIT_ERROR: &str = "()";

/// A Rust failure whose payload the handler does not need to name or keep.
pub const IGNORED_ERROR: &str = "_::Ignored";

/// The unnamed `Box<dyn Any + Send + 'static>` in the result of a thread.
pub const PANIC_ERROR: &str = "Box<dyn_Any+Send>";

/// Why nobody knows what a crate offers.
#[derive(Clone, Debug)]
pub struct Missing {
    pub message: String,
    /// What to do about it, and how that is written.
    pub repair: Option<(&'static str, String)>,
}

/// The public items of a crate, by the path that Rust knows them by.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Api {
    pub items: BTreeMap<String, Item>,
    /// Public derive macros, each mapped to the path where it is defined.
    pub derives: BTreeMap<String, String>,
    /// Which types have a trait, as far as the crate says it.
    pub impls: Vec<Impl>,
    /// The path that a program can use for the one where something is written.
    pub known_as: BTreeMap<String, String>,
}

/// Something that a crate offers.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Type(RustType),
    /// A trait, with the functions that each type with it has.
    Trait(RustTrait),
    /// A function, or why the language cannot call it.
    Function(Callable),
    /// Another name for a type, in the project itself.
    Alias(Shape),
    /// A value with a name.
    Constant(Shape),
    /// Something else, in words.
    Other(String),
}

/// What Rust offers through a trait and what an implementation must supply.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RustTrait {
    pub functions: BTreeMap<String, Callable>,
    /// Whether the trait has an implementation on borrowed text, including default methods.
    pub on_text: bool,
    /// Methods of the concrete `str` and `&str` implementations.
    pub text: BTreeMap<String, Signature>,
    pub required: Vec<String>,
    /// Why this trait cannot be implemented here.
    pub blocked: Option<String>,
}

/// What a function takes and gives, or why the language cannot call it.
pub type Callable = Result<Signature, String>;

/// A type of a crate.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RustType {
    pub path: String,
    /// The names of the types that it leaves open, such as the `W` of `BufWriter<W>`.
    pub open: Vec<String>,
    /// Whether omitting trailing type arguments selects Rust defaults.
    pub has_defaults: bool,
    /// The trailing open parameters whose default is the unit type.
    pub unit_defaults: usize,
    /// Whether the name also denotes a public unit value.
    pub is_unit: bool,
    /// The reason Rust requires a use, empty when the attribute has no message.
    pub must_use: Option<String>,
    /// The lifetime parameters before its type parameters.
    pub lifetimes: usize,
    /// Its functions and methods, or why the language cannot call them.
    pub functions: BTreeMap<String, Callable>,
    /// The constructor of a tuple struct with only public fields.
    pub tuple: Option<Box<Signature>>,
    /// The fields that everybody can read, as they are lent.
    pub fields: BTreeMap<String, Shape>,
    pub constants: BTreeMap<String, Shape>,
    /// Whether Rust requires a wildcard arm when matching the enum externally.
    pub non_exhaustive: bool,
    /// Members whose payload or visibility prevents construction and matching.
    pub unavailable: BTreeMap<String, String>,
    /// The alternatives when a method is defined for concrete forms of this type.
    pub forms: BTreeMap<String, Vec<(Vec<Shape>, Signature)>>,
    /// The variants of an enum or the public fields of a struct in the project.
    pub data: Option<Data>,
}

/// What a type holds, each part with its name. The parts of a tuple have numbers.
#[derive(Clone, Debug, PartialEq)]
pub enum Data {
    /// The fields of a struct.
    Fields(Vec<(String, Shape)>),
    /// The variants of an enum, each with its own parts.
    Variants(Vec<(String, Vec<(String, Shape)>)>),
}

/// The rule that a type has a trait.
#[derive(Clone, Debug, PartialEq)]
pub struct Impl {
    /// The path of the trait.
    pub of: String,
    pub target: Shape,
    /// What the types that the rule leaves open have to have.
    pub open: Vec<Open>,
    /// What an iterator gives, what `Deref` leads to, or what `From` takes.
    pub item: Option<Shape>,
    /// Further associated types declared in this impl.
    pub associated: BTreeMap<String, Shape>,
}

/// A type that is chosen by whoever uses something, and the traits that it needs.
#[derive(Clone, Debug, PartialEq)]
pub struct Open {
    pub name: String,
    pub traits: Vec<String>,
    /// Equalities such as `Iterator<Item = B>`.
    pub equalities: Vec<Equality>,
}

impl Impl {
    /// Whether the implementation records the operator's right operand.
    pub fn binary(path: &str) -> bool {
        matches!(
            path,
            "std::ops::Add" | "std::ops::Sub" | "std::ops::Mul" | "std::ops::Div" | "std::ops::Rem"
        )
    }
}

/// An associated type and the shape it must have.
#[derive(Clone, Debug, PartialEq)]
pub struct Equality {
    pub owner: String,
    pub name: String,
    pub shape: Shape,
}

/// What a method does with the value that it is called on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Receiver {
    Looks,
    Changes,
    UsesUp,
}

/// What a function takes and gives.
#[derive(Clone, Debug, PartialEq)]
pub struct Signature {
    /// Whether the call must be awaited to get its result.
    pub is_async: bool,
    pub must_use: Option<String>,
    /// Nothing when it is called on the type.
    pub receiver: Option<Receiver>,
    /// The names in its own brackets, in the order of Rust.
    pub generics: Vec<String>,
    /// The types that it leaves open, with those of the type that it belongs to.
    pub open: Vec<Open>,
    pub params: Vec<(String, Shape)>,
    pub gives: Shape,
    /// The path of the error that it may give instead.
    pub raises: Option<String>,
    /// The arguments of the error type, before substitution at the call.
    pub error_args: Vec<Shape>,
    /// Which parameters the result looks into.
    pub lends: Vec<usize>,
    /// Whether the result looks into the value that the method is called on.
    pub lends_itself: bool,
    /// Whether the call never comes back, as `-> !` says.
    pub exits: bool,
}

impl Signature {
    /// A direct call with no open types or failures.
    pub fn direct(receiver: Option<Receiver>, gives: Shape) -> Self {
        Self {
            is_async: false,
            must_use: None,
            receiver,
            open: Vec::new(),
            generics: Vec::new(),
            params: Vec::new(),

            gives,
            raises: None,
            error_args: Vec::new(),
            lends: Vec::new(),
            lends_itself: false,
            exits: false,
        }
    }

    /// An exclusive byte-buffer loan may not outlive the operation that fills it.
    pub(super) fn checked_loans(self) -> Result<Self, String> {
        let buffer = |&i: &usize| matches!(self.params[i].1, Shape::MutBytes | Shape::OpenMut(_));
        if self.lends.iter().any(buffer) {
            return Err("the result keeps an exclusive borrow of a byte buffer".into());
        }
        Ok(self)
    }

    /// The inputs borrowed by the result in call order, with the receiver first.
    pub fn borrowed_inputs(&self) -> Vec<usize> {
        let first = usize::from(self.receiver.is_some());
        let receiver = (self.receiver.is_some() && self.lends_itself).then_some(0);
        receiver.into_iter().chain(self.lends.iter().map(|at| at + first)).collect()
    }

    /// Whether it is called on a value of its type.
    pub fn is_method(&self) -> bool {
        self.receiver.is_some()
    }
}

impl Api {
    /// Reads what rustdoc wrote about a crate, which a program calls `name`, and about those that it shows as
    /// its own. Nothing when that has another form.
    pub fn read(texts: &[String], name: &str) -> Option<Api> {
        let docs = texts.iter().map(|text| Json::read(text)).collect::<Option<Vec<Json>>>()?;
        rustdoc::read(&docs.iter().collect::<Vec<&Json>>(), name, Some(Api::standard()), false)
    }

    /// Reads what rustdoc wrote about the project itself, with what only its own files may use.
    pub fn read_own(text: &str, name: &str) -> Option<Api> {
        rustdoc::read(&[&Json::read(text)?], name, Some(Api::standard()), true)
    }

    /// The other crates that one shows as its own, in what rustdoc wrote about it.
    pub fn re_exports(text: &str) -> Vec<String> {
        Json::read(text).map(|doc| rustdoc::re_exports(&doc)).unwrap_or_default()
    }

    /// Reads what rustdoc wrote about the parts of the standard library, of which `std` is the first.
    pub fn read_standard(texts: &[String]) -> Option<Api> {
        let docs = texts.iter().map(|text| Json::read(text)).collect::<Option<Vec<Json>>>()?;
        rustdoc::read(&docs.iter().collect::<Vec<&Json>>(), STANDARD, None, false)
    }

    /// What Rust brings along. It never takes anything back, so a newer Rust has all of it too.
    pub fn standard() -> &'static Api {
        static API: OnceLock<Api> = OnceLock::new();
        API.get_or_init(summary::standard)
    }

    /// Opaque runtime handles for the embedded SQLite module alone.
    pub fn sqlite() -> Apis {
        let mut api = Self::default();
        for ty in ["Handle", "Guard", "Error"] {
            let path = format!("carnelian_std::sqlite::{ty}");
            let kind = RustType { path: path.clone(), ..RustType::default() };
            api.items.insert(path.clone(), Item::Type(kind));

            for of in ["std::clone::Clone", "std::fmt::Debug"] {
                api.impls.push(Impl {
                    of: of.to_owned(),
                    target: Shape::Type(path.clone(), Vec::new()),
                    open: Vec::new(),
                    item: None,
                    associated: BTreeMap::new(),
                });
            }
        }
        [("carnelian_std".to_owned(), Ok(api))].into()
    }

    /// The same as text, for `summary/standard.txt`.
    pub fn summary(&self) -> String {
        summary::write(self)
    }
}
