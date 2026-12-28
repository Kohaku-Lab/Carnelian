//! Classes and functions.

use std::collections::BTreeSet;

use crate::lower::borrowing::Plan;
use crate::lower::errors::raised_type;
use crate::lower::forms::{Field, Function, Helper, Module, Param, Struct};
use crate::lower::names::{name, type_name};
use crate::lower::types::{owned, read};
use crate::lower::values::Rep;
use crate::program::{self, is_public, Program, Role, Variable};
use crate::source::SourceFile;
use crate::types::Type;

/// What the lowering knows while it goes through a program.
pub struct Lowerer<'a> {
    pub file: &'a SourceFile,
    /// The helpers the program needs so far.
    pub helpers: BTreeSet<Helper>,
    /// What is known about the function at hand.
    pub plan: Plan,
    /// How each of its variables is held.
    pub reps: Vec<Rep>,
    /// The type of what the function raises, if it raises something.
    pub raises: Option<String>,
    /// Whether that type is for several errors.
    pub raises_several: bool,
    /// The functions with several errors that are passed on, with these errors, and the types they
    /// turn into.
    pub conversions: BTreeSet<((String, Vec<String>), String)>,
}

/// The Rust of a program that has no mistake.
pub fn lower(program: &Program, file: &SourceFile) -> Module {
    let mut lowerer = Lowerer {
        file,
        helpers: BTreeSet::new(),
        plan: Plan::default(),
        reps: Vec::new(),
        raises: None,
        raises_several: false,
        conversions: BTreeSet::new(),
    };

    let structs = program.classes.iter().map(class).collect();
    let functions = program.functions.iter().map(|one| lowerer.function(one)).collect();
    let error_sets = program.functions.iter().filter_map(|one| lowerer.error_set(one)).collect();

    // An error that a function shows has to have a name outside of the helpers.
    let mut shows = Vec::new();
    if program.functions.iter().any(|one| one.raises.iter().any(|error| error == "ParseError")) {
        lowerer.needs(Helper::ParseError);
        shows.push("ParseError");
    }

    Module { shows, structs, error_sets, functions, helpers: lowerer.helpers }
}

impl Lowerer<'_> {
    /// A function with its body.
    fn function(&mut self, function: &program::Function) -> Function {
        self.plan = Plan::new(function);
        self.reps = function.vars.iter().map(rep).collect();

        self.raises = raised_type(&function.name, &function.raises);
        self.raises_several = function.raises.len() > 1;

        let params = function.params.iter().map(param).collect();
        let gives = match (&function.gives, &self.raises) {
            (Type::None, None) => None,
            (ty, None) => Some(owned(ty)),
            (ty, Some(error)) => Some(format!("Result<{}, {error}>", owned(ty))),
        };

        Function {
            public: is_public(&function.name),
            name: name(&function.name),
            params,
            gives,
            body: self.body(&function.body),
            span: function.span,
        }
    }
}

/// How a variable is held.
fn rep(var: &Variable) -> Rep {
    match (&var.role, &var.ty) {
        (_, ty) if ty.is_plain() => Rep::Plain,
        (Role::Param, Type::Str | Type::List(_)) => Rep::Slice,
        (Role::Param | Role::Item(_), _) => Rep::Ref,
        (Role::Local, _) => Rep::Place,
        (Role::Waiting, _) => Rep::New,
    }
}

/// A class.
fn class(one: &program::Class) -> Struct {
    let fields = one.fields.iter().map(|field| Field {
        public: is_public(&field.name),
        name: name(&field.name),
        ty: owned(&field.ty),
    });

    Struct {
        public: is_public(&one.name),
        name: type_name(&one.name),
        fields: fields.collect(),
        is_error: one.is_error,
        span: one.span,
    }
}

/// A parameter.
fn param(one: &program::Param) -> Param {
    Param { name: name(&one.name), ty: read(&one.ty) }
}
