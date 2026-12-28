//! Classes and functions.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::lower::errors::{full_name, set_names};
use crate::lower::forms::{Field, Function, Helper, Module, Param, Struct};
use crate::lower::names::{method_name, name, type_name};
use crate::lower::plan::Plan;
use crate::lower::types::{owned, param};
use crate::lower::values::Rep;
use crate::program::{self, is_public, Mode, Program, Role, VarId, Variable};
use crate::source::SourceFile;
use crate::types::Type;

/// What the lowering knows while it goes through a program.
pub struct Lowerer<'a> {
    pub file: &'a SourceFile,
    /// Whether nobody keeps that file, so that no message may name it.
    pub stands_alone: bool,
    /// The helpers the program needs so far.
    pub helpers: BTreeSet<Helper>,
    /// What is known about the function at hand.
    pub plan: Plan,
    /// How each of its variables is held.
    pub reps: Vec<Rep>,
    /// The variables whose names mean the value in them, which is not `None`, and how that is held.
    pub asked: HashMap<VarId, Rep>,
    /// The type of what the function raises, if it raises something.
    pub raises: Option<String>,
    /// Whether that type is for several errors.
    pub raises_several: bool,
    /// The path of each type of a crate that has a name in the program.
    pub imports: BTreeMap<String, String>,
    /// The types of the fields of each class.
    pub fields: HashMap<String, Vec<Type>>,
    /// The classes that the program writes as text.
    pub shown: BTreeSet<String>,
    /// The types for the errors of the functions that raise several, by the names of these.
    pub sets: HashMap<String, String>,
    /// The functions with several errors that are passed on, with these errors, and the types they
    /// turn into.
    pub conversions: BTreeSet<((String, Vec<String>), String)>,
}

/// The Rust of a program that has no mistake. It `stands_alone` when nobody keeps the `.crn` file.
pub fn lower(program: &Program, file: &SourceFile, stands_alone: bool) -> Module {
    let mut lowerer = Lowerer::new(program, file, stands_alone);
    let mut structs: Vec<Struct> = program.classes.iter().map(|one| lowerer.class(one)).collect();
    let functions = program.functions.iter().map(|one| lowerer.function(one, None)).collect();

    let all: Vec<(&program::Function, Option<&str>)> = program.all_functions().collect();
    let error_sets = all.iter().filter_map(|(one, class)| lowerer.error_set(one, *class)).collect();

    // Every line is known now, and so is what is written as text.
    for (one, class) in structs.iter_mut().zip(&program.classes) {
        one.is_shown = lowerer.shown.contains(&class.name);
    }

    // An error that a function shows has to have a name outside of the helpers.
    let mut shows = Vec::new();
    if all.iter().any(|(one, _)| one.raises.iter().any(|error| error == "ParseError")) {
        lowerer.needs(Helper::ParseError);
        shows.push("ParseError");
    }

    let python = lowerer.python(program);
    Module {
        stands_alone,
        doc: program.doc.clone(),
        shows,
        structs,
        error_sets,
        functions,
        helpers: lowerer.helpers,
        python,
    }
}

impl<'a> Lowerer<'a> {
    /// What is known before the first line of a program.
    fn new(program: &Program, file: &'a SourceFile, stands_alone: bool) -> Self {
        let fields = program.classes.iter().map(|class| {
            let types = class.fields.iter().map(|field| field.ty.clone());
            (class.name.clone(), types.collect())
        });

        Self {
            file,
            stands_alone,
            helpers: BTreeSet::new(),
            plan: Plan::default(),
            reps: Vec::new(),
            asked: HashMap::new(),
            raises: None,

            raises_several: false,
            imports: program.imports.clone(),
            fields: fields.collect(),
            shown: BTreeSet::new(),
            sets: set_names(program),
            conversions: BTreeSet::new(),
        }
    }
}

impl Lowerer<'_> {
    /// A class with its methods.
    fn class(&mut self, one: &program::Class) -> Struct {
        let fields = one.fields.iter().map(|field| Field {
            public: is_public(&field.name),
            name: name(&field.name),
            ty: owned(&field.ty),
            span: field.span.unwrap_or(one.span),
        });
        let methods = one.methods.iter().map(|method| self.function(method, Some(&one.name)));

        Struct {
            public: is_public(&one.name),
            name: type_name(&one.name),
            written: one.name.clone(),
            doc: one.doc.clone(),
            fields: fields.collect(),
            is_error: one.is_error,
            is_shown: false,
            methods: methods.collect(),
            span: one.span,
        }
    }

    /// A function with its body. A method belongs to `class`.
    fn function(&mut self, function: &program::Function, class: Option<&str>) -> Function {
        self.plan = Plan::new(function);
        self.reps = function.vars.iter().map(rep).collect();

        self.raises = self.raised_type(&full_name(&function.name, class), &function.raises);
        self.raises_several = function.raises.len() > 1;

        let gives = match (&function.gives, &self.raises) {
            (Type::None, None) => None,
            (ty, None) => Some(owned(ty)),
            (ty, Some(error)) => Some(format!("Result<{}, {error}>", owned(ty))),
        };
        let params = function
            .params
            .iter()
            .map(|one| Param { name: name(&one.name), ty: param(&one.ty, one.mode) });

        Function {
            public: is_public(&function.name),
            name: if class.is_some() { method_name(&function.name) } else { name(&function.name) },
            doc: function.doc.clone(),
            receiver: function.receiver.map(|mode| match mode {
                Mode::Mutable => "&mut self",
                Mode::Read | Mode::Take => "&self",
            }),
            params: params.collect(),

            gives,
            raises: self.raises.is_some(),
            body: self.body(&function.body),
            span: function.span,
        }
    }
}

/// How a variable is held.
fn rep(var: &Variable) -> Rep {
    if var.ty.is_plain() {
        return Rep::Plain;
    }

    match (&var.role, &var.ty) {
        (Role::Me(Mode::Mutable) | Role::Param(Mode::Mutable), _) => Rep::MutRef,
        (Role::Param(Mode::Read), Type::Maybe(_)) => Rep::Inside,
        (Role::Param(Mode::Read), Type::Str | Type::List(_)) => Rep::Slice,
        (Role::Me(_) | Role::Param(Mode::Read) | Role::Item, _) => Rep::Ref,
        (Role::Param(Mode::Take) | Role::Local, _) => Rep::Place,
        (Role::Waiting, _) => Rep::New,
    }
}
