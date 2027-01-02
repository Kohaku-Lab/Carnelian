//! What Python may use of a file.
//!
//! - `params`: how an argument comes over, and how much of a result nobody else has

mod params;

use crate::program::{KnownErrors, MethodKind};
use crate::source::Span;
use crate::types::Type;

pub use params::{Placing, PyDefault, PyParam, Way};

/// The classes, errors and functions that Python sees.
#[derive(Clone, Debug)]
pub struct Binding {
    /// Whether Python gets nothing of it, and only other files ask for its errors.
    pub is_hidden: bool,
    /// The files that know which exception an error is.
    pub known_errors: KnownErrors,
    /// Exceptions can carry earlier errors during cleanup.
    pub contexts: bool,
    pub parse_history: bool,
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
    /// What PyO3 makes for an error, which has its name only where Rust writes it so.
    pub exception: String,
    /// The handle for an object of this very class, where others are a kind of it.
    pub exact: Option<String>,
    /// The exception above an error, by its path in Rust and its name in Python.
    pub base: Option<(String, String)>,
    /// Whether an error below may stand in the place of this one.
    pub is_open_error: bool,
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
    /// Whether its objects can stand right inside of others.
    pub is_handed: bool,
    pub methods: Vec<PyFunction>,
    pub span: Span,
}

/// How a method gets an object that can stand right inside of another one.
#[derive(Clone, Debug)]
pub enum OnPlace {
    /// Wherever it stands, as a function of the data with this name.
    Anywhere(String),
    /// By a pointer of its own, with this kind of handle.
    Handle(&'static str),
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
    /// Whether values can stand right inside of each other without an end.
    pub is_deep: bool,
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
    /// Whether its objects can stand right inside of others.
    pub is_handed: bool,
    /// Whether its values can stand right inside of each other without an end.
    pub is_deep: bool,
}

/// A function or a method.
#[derive(Clone, Debug)]
pub struct PyFunction {
    /// Its name in Python.
    pub name: String,
    /// The Rust function that Python calls.
    pub wrapper: String,
    pub rust: String,
    /// The text that says what it does.
    pub doc: Option<String>,
    /// Whether this method is an instance method, `@staticmethod`, or `@classmethod`.
    pub method_kind: MethodKind,
    /// Whether the method acts on a shared class instance.
    pub on_handle: bool,
    /// Whether that object can stand right inside of another one, and the data that has the method then.
    pub on_place: Option<OnPlace>,
    /// Whether a method changes its object.
    pub changes: bool,
    /// Whether others of Python run meanwhile.
    pub releases: bool,
    /// A private entry for a detached call, and whether it returns container identities.
    pub detached: Option<bool>,
    /// The fixed-length path for compatible Python buffers.
    pub buffers: Option<crate::program::Buffers>,
    /// Whether what a method gives is its object.
    pub gives_itself: bool,
    pub params: Vec<PyParam>,
    pub gives: Type,
    /// Whether that is handed over without a pointer.
    pub gives_own: bool,
    /// The Rust type of what it gives.
    pub gives_rust: String,
    /// A returned collection that must shed its handle before reattaching.
    pub returns_handle: bool,
    /// The pointer that an object gets which the function hands over.
    pub handle: Option<String>,
    /// The Rust names of the errors it raises.
    pub raises: Vec<String>,
    /// The type for them when there are several.
    pub raises_as: Option<String>,
    pub span: Span,
}

impl PyClass {
    /// What makes an object of it.
    pub fn taken(&self) -> Vec<PyParam> {
        let all = self.maker.as_ref().map_or(&self.fields, |maker| &maker.params);
        all.iter().filter(|one| !one.is_hidden).cloned().collect()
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

    /// All field, constant, parameter and result types crossing the boundary, hidden fields too.
    pub fn types(&self) -> impl Iterator<Item = &Type> {
        let fields = self.classes.iter().flat_map(|class| &class.fields);
        let hidden = fields.filter(|field| field.is_hidden).map(|field| &field.ty);
        self.seen().chain(hidden)
    }

    /// The same without what only `pickle` gets.
    pub fn seen(&self) -> impl Iterator<Item = &Type> {
        let fields = self.classes.iter().chain(&self.errors).flat_map(|class| &class.fields);
        let fields = fields.filter(|field| !field.is_hidden);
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
