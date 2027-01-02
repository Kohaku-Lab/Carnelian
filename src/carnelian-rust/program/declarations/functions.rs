//! Functions, and what they take.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::program::{Expr, Lent, MethodKind, Mode, Passing, Stmt, VarId, Variable};
use crate::source::Span;
use crate::types::{Type, TypeParam};

/// A function and its body.
#[derive(Clone, Debug, std::default::Default)]
pub struct Function {
    pub yields: bool,
    pub is_async: bool,
    pub name: String,
    /// Those above it, each with the error that its wrapper expects.
    pub decorators: Vec<(String, Option<String>)>,
    pub doc: Option<String>,
    pub is_test: bool,
    /// The private body of a local function.
    pub is_local: bool,
    pub is_python: bool,
    /// Whether others of Python run meanwhile, if the program says that.
    pub releases: Option<bool>,
    /// Whether they do, which the check works out for a function that Python may call.
    pub detaches: bool,
    pub generics: Vec<TypeParam>,
    pub copied_types: BTreeSet<String>,
    /// Whether it is an `__enter__` that gives the object itself.
    pub gives_itself: bool,
    /// Whether it is that of another class, and may be there without anybody calling it.
    pub is_spare: bool,
    /// The original method name when this is an internal copy made for a `super()` call.
    pub above_of: Option<String>,
    /// The source function whose parameters a private worker represents.
    pub worker_of: Option<String>,
    /// The trait of the program that a method is for.
    pub contract: Option<String>,
    /// Whether this method is an instance method, `@staticmethod`, or `@classmethod`.
    pub method_kind: MethodKind,
    /// What a method may do with its `self`.
    pub receiver: Option<Mode>,
    pub params: Vec<Param>,
    /// Calls whose private entry borrows inputs, hands back a complete result, or both.
    pub worker_calls: Vec<crate::program::WorkerCall>,
    /// The parts built without local handles in a private worker.
    pub packed: BTreeMap<usize, crate::program::Packed>,
    /// Parts built by inline jobs in this body.
    pub inline_parts: BTreeMap<usize, crate::program::Packed>,
    /// The fields of the classes here that have their things themselves, without a pointer.
    pub own_fields: Arc<BTreeSet<(String, String)>>,
    /// The classes of the program that others are a kind of, once all files are known.
    pub parents: Arc<BTreeSet<String>>,
    /// Its variables; those of the parameters come first.
    pub vars: Vec<Variable>,
    /// Names that may be assigned again while a function keeps them.
    pub captures: Vec<Captured>,
    /// For each local function called directly, the inputs to read at each call.
    pub late: BTreeMap<VarId, Vec<VarId>>,
    pub gives: Type,
    /// Whether a call of it never comes back.
    pub exits: bool,
    /// What it looks at, when it is a `view`.
    pub lent: Option<Lent>,
    /// For an `own` result, what the caller gets itself, with no pointer to it.
    pub gives_own: Option<Box<Type>>,
    /// The names of the errors it may raise.
    pub raises: Vec<String>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

/// A binding read by a closure at `at`. A direct call can supply its current value.
#[derive(Clone, Debug)]
pub struct Captured {
    pub at: Span,
    pub var: VarId,
    pub direct: Option<VarId>,
    /// Repair for a non-transferable capture, needed only when the callback actually escapes.
    pub factory: Option<String>,
}

/// What a function takes, or a class holds, under a name.
#[derive(Clone, Debug)]
pub struct Param {
    pub mode: Mode,
    pub passing: Passing,
    pub name: String,
    pub ty: Type,
    /// Whether the type was left open, so that even a small value is lent.
    pub is_open: bool,
    /// Whether the first line says that this is only lent for as long as the function runs.
    pub is_view: bool,
    /// Whether this optional field breaks a recursive type cycle and is stored as `Option<Box<T>>`.
    pub boxed: bool,
    pub default: Option<Default>,
    /// Where the program writes it, if it does.
    pub span: Option<Span>,
}

/// The value when none is given.
#[derive(Clone, Debug)]
pub struct Default {
    pub value: Expr,
    /// How the program writes it.
    pub written: String,
}
