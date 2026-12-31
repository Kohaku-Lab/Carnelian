//! What Python may use of a file.

use crate::form::rust::Expr;
use crate::program::MethodKind;
use crate::program::Passing;
use crate::source::Span;
use crate::types::Type;

/// The classes, errors and functions that Python sees.
#[derive(Clone, Debug)]
pub struct Binding {
    /// Exceptions can carry earlier errors during cleanup.
    pub contexts: bool,
    pub classes: Vec<PyClass>,
    pub enums: Vec<PyEnum>,
    pub errors: Vec<PyClass>,
    /// Standard library errors and the built-in exceptions that carry their fields.
    pub library_errors: Vec<(PyClass, &'static str)>,
    pub functions: Vec<PyFunction>,
    /// The traits whose methods these types have.
    pub uses: Vec<String>,
    /// Types of other files that have a binding.
    pub near: Vec<PyNear>,
    /// Whether something stands right inside of an object that it meets.
    pub has_own_fields: bool,
    /// Distinct types that go over as scalar values.
    pub distinct: Vec<String>,
    /// Whether a text can be no number, which is an error of its own.
    pub reads_numbers: bool,
    /// Optional function path that captures a Carnelian traceback on a panic.
    pub traceback: Option<String>,
}

/// A class or enum constant shown to Python.
#[derive(Clone, Debug)]
pub struct PyConst {
    /// Its name in Python.
    pub python: String,
    /// The Rust expression that reads it from inside `mod python`.
    pub rust_expr: String,
    pub ty: Type,
    pub span: Span,
}

/// A class with what Python sees of it.
#[derive(Clone, Debug)]
pub struct PyClass {
    /// Its name in Rust.
    pub name: String,
    /// The Rust struct that holds the fields.
    pub data: String,
    /// Its name in Python.
    pub python: String,
    /// The text that says what it is for.
    pub doc: Option<String>,
    pub consts: Vec<PyConst>,
    pub fields: Vec<PyParam>,
    /// What makes one, if that is not to give each field a value.
    pub maker: Option<PyFunction>,
    /// Whether two of them can be compared.
    pub is_equal: bool,
    /// Whether something stands right inside of it.
    pub owns_parts: bool,
    pub methods: Vec<PyFunction>,
    pub span: Span,
}

/// An enum with what Python sees of it.
#[derive(Clone, Debug)]
pub struct PyEnum {
    /// Its name in Rust.
    pub name: String,
    /// Its name in Python.
    pub python: String,
    /// The text that says what it is for.
    pub doc: Option<String>,
    /// Whether a dict of Python can have it as a key.
    pub is_key: bool,
    pub consts: Vec<PyConst>,
    pub variants: Vec<PyVariant>,
    pub methods: Vec<PyFunction>,
    pub span: Span,
}

/// One of an enum.
#[derive(Clone, Debug)]
pub struct PyVariant {
    /// Its name in Rust.
    pub name: String,
    /// Its name in Python.
    pub python: String,
    pub fields: Vec<PyParam>,
    /// For each field, whether it is a value of the same enum.
    pub is_inside: Vec<bool>,
    pub span: Span,
}

/// A type of another file.
#[derive(Clone, Debug)]
pub struct PyNear {
    /// Its name in Rust, from inside of the binding.
    pub rust: String,
    /// The struct with the fields of a class, for a parameter that takes a copy.
    pub data: Option<String>,
    /// The module that has the binding of its file.
    pub binding: String,
    pub is_error: bool,
}

/// A function or a method.
#[derive(Clone, Debug)]
pub struct PyFunction {
    /// Its name in Python.
    pub name: String,
    pub rust: String,
    /// The text that says what it does.
    pub doc: Option<String>,
    /// Whether this method is an instance method, `@staticmethod`, or `@classmethod`.
    pub method_kind: MethodKind,
    /// Whether the method acts on a shared class instance.
    pub on_handle: bool,
    /// Whether a method changes its object.
    pub changes: bool,
    /// Whether others of Python run meanwhile.
    pub releases: bool,
    /// A private entry for a detached call, and whether it returns container identities.
    pub detached: Option<bool>,
    /// Whether what a method gives is its object.
    pub gives_itself: bool,
    /// Whether that object could be in one of the arguments.
    pub meets_itself: bool,
    pub params: Vec<PyParam>,
    pub gives: Type,
    /// The Rust type of what it gives.
    pub gives_rust: String,
    /// A returned collection that must shed its handle before reattaching.
    pub returns_handle: bool,
    /// The pointer that an object gets which the function hands over.
    pub handle: Option<String>,
    pub owns: Owns,
    /// The Rust names of the errors it raises.
    pub raises: Vec<String>,
    /// The type for them when there are several.
    pub raises_as: Option<String>,
    pub span: Span,
}

/// What a function takes, or a class holds.
#[derive(Clone, Debug)]
pub struct PyParam {
    pub passing: Passing,
    /// Its name in Rust.
    pub name: String,
    /// Its name in the program.
    pub written: String,
    pub ty: Type,
    /// The Rust type of a value that somebody owns.
    pub rust: String,
    pub way: Way,
    /// Whether Rust borrows just the contents of this collection.
    pub is_view: bool,
    pub default: Option<PyDefault>,
    /// The parameters before the call that change what could also be in this one. `self` is the object of a
    /// method.
    pub meets: Vec<String>,
    /// Whether it is a field that others may use.
    pub is_public: bool,
    /// Whether it is a field that is none of what makes an object.
    pub is_hidden: bool,
}

/// The value when Python gives none.
#[derive(Clone, Debug)]
pub struct PyDefault {
    pub value: Expr,
    /// How the program writes it.
    pub written: String,
}

/// How an argument comes from Python to a function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// As a value of its own.
    Value,
    /// As a text that is only read.
    Text,
    /// As a value of its own that is only read.
    Look,
    /// As a value of its own or `None`, that is only read.
    Maybe,
    /// As the object that Python has, to be read.
    Object,
    /// As the object that Python has, lent to be changed.
    ChangedObject,
    /// As a value of its own that goes back into the list of Python.
    ChangedList,
    /// As a value of its own that goes back into the dict of Python.
    ChangedDict,
    /// As a value of its own that goes back into the set of Python.
    ChangedSet,
}

impl Way {
    /// Whether the call changes a list, a dict or a set of Python.
    pub fn is_changed(self) -> bool {
        matches!(self, Way::ChangedList | Way::ChangedDict | Way::ChangedSet)
    }
}

/// How much of a result nobody else has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owns {
    Nothing,
    /// The list or dict, and not what is in it.
    Outside,
    All,
}

impl PyClass {
    /// What makes an object of it.
    pub fn taken(&self) -> Vec<PyParam> {
        let all = self.maker.as_ref().map_or(&self.fields, |maker| &maker.params);
        all.iter().filter(|one| !one.is_hidden).cloned().collect()
    }
}

impl PyParam {
    /// The place of a bare star before the keyword-only arguments, if needed.
    pub fn star_before(params: &[Self]) -> Option<usize> {
        let at = params.iter().position(|one| one.passing != Passing::Either)?;
        (params[at].passing == Passing::Keyword).then_some(at)
    }

    /// Whether the object of Python is needed beside its value.
    pub fn is_kept(&self) -> bool {
        !self.meets.is_empty() && !self.way.is_changed()
    }

    /// Whether it comes as `crn::Given`, which knows more than PyO3 or keeps the object.
    pub fn is_given(&self) -> bool {
        if self.passing.collects() {
            return false;
        }
        let has_own = self.ty.has(&|ty| {
            matches!(ty, Type::BigInt | Type::Dict(..) | Type::Set(_) | Type::Distinct(..))
                || matches!(ty, Type::Class(..) | Type::List(_) | Type::Enum(_))
        });
        self.is_kept() || self.rust.starts_with("Option<Box<") || has_own && !self.way.is_changed()
    }

    /// Its name in Python.
    pub fn python(&self) -> &str {
        &self.written
    }
}

impl Binding {
    /// Every function and method.
    pub fn all_functions(&self) -> impl Iterator<Item = &PyFunction> {
        let classes = self.classes.iter();
        let classes = classes.flat_map(|class| class.maker.iter().chain(&class.methods));
        let enums = self.enums.iter().flat_map(|one| &one.methods);
        classes.chain(enums).chain(&self.functions)
    }

    /// Whether a type like this goes over to Python, or comes from there.
    pub fn has(&self, is_it: &dyn Fn(&Type) -> bool) -> bool {
        self.types().any(|ty| ty.has(is_it))
    }

    /// All field, constant, parameter and result types crossing the boundary.
    pub fn types(&self) -> impl Iterator<Item = &Type> {
        let fields = self.classes.iter().chain(&self.errors).flat_map(|class| &class.fields);
        let class_consts = self.classes.iter().flat_map(|class| &class.consts);
        let enum_consts = self.enums.iter().flat_map(|one| &one.consts);
        let consts = class_consts.chain(enum_consts).map(|one| &one.ty);
        let variants = self.enums.iter().flat_map(|one| &one.variants);
        let parts = variants.flat_map(|variant| &variant.fields);
        let params = self.all_functions().flat_map(|function| &function.params);
        let gives = self.all_functions().map(|function| &function.gives);

        fields.chain(parts).chain(params).map(|param| &param.ty).chain(consts).chain(gives)
    }
}
