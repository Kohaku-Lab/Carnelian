//! Functions, and what they take.

use crate::form::rust::Stmt;
use crate::layout::has_upper;
use crate::source::Span;

/// `fn name(params) -> gives { body }`.
#[derive(Clone, Debug, Default)]
pub struct Function {
    pub producer: Option<Producer>,
    /// A private fixed-length entry used only by the Python binding.
    pub python_only: bool,
    pub is_async: bool,
    pub decorators: Vec<String>,
    /// The stored callback of a decorated function.
    pub wrapped: Option<String>,
    pub public: bool,
    pub name: String,
    pub written: String,
    /// `<T: Clone>`, or nothing.
    pub generics: String,
    /// Open types whose contents this function copies.
    pub apart: Vec<String>,
    /// Whether it may be there without anybody calling it.
    pub is_spare: bool,
    pub doc: Option<String>,
    /// The `&self` or `&mut self` of a method.
    pub receiver: Option<&'static str>,
    /// The object as a parameter, where a method takes it wherever it stands.
    pub anywhere: Option<Param>,
    pub params: Vec<Param>,
    pub gives: Option<String>,
    /// Whether what it gives is a `Result`.
    pub raises: bool,
    /// Whether a value may be replaced before anybody looks at it, because something could fail between.
    pub is_replaced: bool,
    /// Whether `cargo test` runs it.
    pub is_test: bool,
    /// Whether the function or any of its parameters or locals has an uppercase ASCII letter.
    pub has_upper: bool,
    /// Whether any generic type parameter does not start with an uppercase ASCII letter.
    pub has_lower_type: bool,
    pub body: Vec<Stmt>,
    pub span: Span,
}

impl Function {
    /// A method without lines, which only gives something that is there for good or shared.
    pub fn asks(name: String, gives: String, span: Span) -> Self {
        let gives = Some(gives.replace('&', "&'static "));
        let has_upper = has_upper(&name);
        Self {
            public: true,
            name,
            gives,
            has_upper,
            receiver: Some("&self"),
            span,
            ..Self::default()
        }
    }
}

/// The inputs retained by a yielding function and the output that receives each item.
#[derive(Clone, Debug)]
pub struct Producer {
    pub output: String,
    pub site: String,
    pub inputs: Vec<Stmt>,
}

/// `[mut ]name: ty`.
#[derive(Clone, Debug)]
pub struct Param {
    pub mutable: bool,
    pub name: String,
    pub ty: String,
}
