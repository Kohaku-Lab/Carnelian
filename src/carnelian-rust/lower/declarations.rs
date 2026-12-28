//! Classes and functions.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::lower::borrowing::Plan;
use crate::lower::forms::{Field, Function, Helper, Module, Param, Struct};
use crate::lower::names::{name, type_name};
use crate::lower::types::{owned, read};
use crate::lower::values::Rep;
use crate::program::{self, is_public, Program};
use crate::source::SourceFile;
use crate::types::Type;

/// What the lowering knows while it goes through a program.
pub struct Lowerer<'a> {
    pub file: &'a SourceFile,
    /// The helpers the program needs so far.
    pub helpers: BTreeSet<Helper>,
    /// What is known about the function at hand.
    pub plan: Plan,
    /// The names inside it, as far as it was lowered.
    pub locals: HashMap<String, Local>,
    /// Those that have their `let`.
    pub declared: HashSet<String>,
}

/// A name inside a function.
#[derive(Clone)]
pub struct Local {
    /// Its name in Rust.
    pub name: String,
    pub rep: Rep,
    /// Whether it is a list that holds references.
    pub is_view: bool,
}

/// The Rust of a program that has no mistake.
pub fn lower(program: &Program, file: &SourceFile) -> Module {
    let mut lowerer = Lowerer {
        file,
        helpers: BTreeSet::new(),
        plan: Plan::default(),
        locals: HashMap::new(),
        declared: HashSet::new(),
    };

    let structs = program.classes.iter().map(class).collect();
    let functions = program.functions.iter().map(|one| lowerer.function(one)).collect();

    Module { structs, functions, helpers: lowerer.helpers }
}

impl Lowerer<'_> {
    /// A function with its body.
    fn function(&mut self, function: &program::Function) -> Function {
        self.open_function(function);

        let params = function.params.iter().map(param).collect();
        let gives = match &function.gives {
            Type::None => None,
            ty => Some(owned(ty)),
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

    /// Takes the parameters as the only names.
    fn open_function(&mut self, function: &program::Function) {
        self.plan = Plan::new(function);
        self.declared.clear();
        self.locals.clear();

        for param in &function.params {
            let rep = match &param.ty {
                Type::Str | Type::List(_) => Rep::Slice,
                Type::Class(_) => Rep::Ref,
                _ => Rep::Plain,
            };
            let local = Local { name: name(&param.name), rep, is_view: false };
            self.locals.insert(param.name.clone(), local);
        }
    }

    /// Runs `inside` with one more name, which is gone after it.
    pub fn with_local<T>(
        &mut self,
        name: &str,
        local: Local,
        inside: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let before = self.locals.insert(name.to_owned(), local);
        let result = inside(self);

        match before {
            Some(before) => self.locals.insert(name.to_owned(), before),
            None => self.locals.remove(name),
        };
        result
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
        span: one.span,
    }
}

/// A parameter.
fn param(one: &program::Param) -> Param {
    Param { name: name(&one.name), ty: read(&one.ty) }
}
