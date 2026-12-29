//! Classes and functions.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::lower::errors::{full_name, set_names};
use crate::lower::failing::{AtLast, Looping, Trying};
use crate::lower::forms::{Enum, Field, Function, Helper, Module, Param, Struct};
use crate::lower::named::variants_of;
use crate::lower::names::{method_name, name, type_name};
use crate::lower::plan::Plan;
use crate::lower::types::{owned, param};
use crate::lower::values::Rep;
use crate::program::{self, is_public, Mode, Program, Role, VarId, Variable};
use crate::source::SourceFile;
use crate::types::{short, Type};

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
    /// The type of each of them.
    pub types: Vec<Type>,
    /// Those that are references to something small.
    pub derefs: HashSet<VarId>,
    /// The variables whose names mean the value in them, which is not `None`, and how that is held.
    pub asked: HashMap<VarId, Rep>,
    /// The type of what the function raises, if it raises something.
    pub raises: Option<String>,
    /// The type of what the function gives, with its errors.
    pub result: Option<String>,
    /// Whether that type is for several errors.
    pub raises_several: bool,
    /// The path of each type of a crate that has a name in the program.
    pub imports: BTreeMap<String, String>,
    /// The types of the fields of each class.
    pub fields: HashMap<String, Vec<Type>>,
    /// The parts of each variant of an enum, by the names of both.
    pub variants: HashMap<(String, String), Vec<program::Param>>,
    /// The classes that are errors.
    pub errors: HashSet<String>,
    /// The classes and enums that the program writes as text.
    pub shown: BTreeSet<String>,
    /// The types for the errors of the functions that raise several, by the names of these.
    pub sets: HashMap<String, String>,
    /// The functions with several errors that are passed on, with these errors, and the types they
    /// turn into.
    pub conversions: BTreeSet<((String, Vec<String>), String)>,
    /// The types that other files have for a text which is no number, and that become the one of this file.
    pub parses: BTreeSet<String>,

    /// Every `try` around the line at hand, the lines behind each `finally` around it, and the loops.
    pub tries: Vec<Trying>,
    pub at_last: Vec<AtLast>,
    pub loops: Vec<Looping>,
    /// How many blocks with a label are around it, and how many loops the function has so far.
    pub blocks: usize,
    pub count_of_loops: usize,
    /// What the error of each `except` around is called.
    pub causes: Vec<String>,
}

/// The Rust of a program that has no mistake. It `stands_alone` when nobody keeps the `.crn` file.
pub fn lower(program: &Program, file: &SourceFile, stands_alone: bool) -> Module {
    let mut lowerer = Lowerer::new(program, file, stands_alone);
    let consts = program.consts.iter().map(|one| lowerer.constant(one)).collect();
    let mut enums: Vec<Enum> = program.enums.iter().map(|one| lowerer.enumeration(one)).collect();
    let mut structs: Vec<Struct> = program.classes.iter().map(|one| lowerer.class(one)).collect();
    let functions = program.functions.iter().map(|one| lowerer.function(one, None)).collect();

    let all: Vec<(&program::Function, Option<&str>)> = program.all_functions().collect();
    let error_sets = all.iter().filter_map(|(one, class)| lowerer.error_set(one, *class)).collect();

    // Every line is known now, and so is what is written as text.
    for (one, class) in structs.iter_mut().zip(&program.classes) {
        one.is_shown = lowerer.shown.contains(&class.name);
    }
    for (one, written) in enums.iter_mut().zip(&program.enums) {
        one.is_shown = lowerer.shown.contains(&written.name);
    }

    let (shown_structs, shown_enums) = lowerer.shown_of_others(program);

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
        consts,
        structs,
        enums,
        shown_structs,
        shown_enums,

        error_sets,
        functions,
        parses: lowerer.parses.into_iter().collect(),
        helpers: lowerer.helpers,
        python,
    }
}

impl<'a> Lowerer<'a> {
    /// What is known before the first line of a program.
    fn new(program: &Program, file: &'a SourceFile, stands_alone: bool) -> Self {
        let classes = || program.classes.iter().chain(&program.others);
        let fields = classes().map(|class| {
            let types = class.fields.iter().map(|field| field.ty.clone());
            (class.name.clone(), types.collect())
        });

        let errors = classes().filter(|class| class.is_error);
        Self {
            file,
            stands_alone,
            helpers: BTreeSet::new(),
            plan: Plan::default(),
            reps: Vec::new(),
            types: Vec::new(),
            derefs: HashSet::new(),
            asked: HashMap::new(),
            raises: None,
            result: None,

            raises_several: false,
            imports: program.imports.clone(),
            fields: fields.collect(),
            variants: variants_of(program).into_iter().collect(),
            errors: errors.map(|class| class.name.clone()).collect(),
            shown: BTreeSet::new(),
            sets: set_names(program).into_iter().chain(program.sets.clone()).collect(),
            conversions: BTreeSet::new(),
            parses: BTreeSet::new(),

            tries: Vec::new(),
            at_last: Vec::new(),
            loops: Vec::new(),
            blocks: 0,
            count_of_loops: 0,
            causes: Vec::new(),
        }
    }
}

impl Lowerer<'_> {
    /// What another file declares and this one writes as text, by a rule of its own.
    fn shown_of_others(&mut self, program: &Program) -> (Vec<Struct>, Vec<Enum>) {
        let structs = program.others.iter().filter_map(|one| {
            let is_shown = self.shown.contains(&one.name);
            is_shown.then(|| self.class(one))
        });
        let structs = structs.collect();

        let enums = program.other_enums.iter().filter_map(|one| {
            let is_shown = self.shown.contains(&one.name);
            is_shown.then(|| self.enumeration(one))
        });
        (structs, enums.collect())
    }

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
            written: short(&one.name).to_owned(),
            doc: one.doc.clone(),
            fields: fields.collect(),
            is_error: one.is_error,
            is_shown: false,
            methods: methods.collect(),
            span: one.span,
        }
    }

    /// A function with its body. A method belongs to `class`.
    pub fn function(&mut self, function: &program::Function, class: Option<&str>) -> Function {
        self.plan = Plan::new(function);
        let vars = function.vars.iter().enumerate();
        let reps = vars.map(|(var, one)| match one.role {
            // One with a line of its own stays there until its last use.
            Role::Waiting if self.plan.has_line(var) && !one.ty.is_plain() => Rep::Place,
            _ => rep(one),
        });
        self.reps = reps.collect();
        self.types = function.vars.iter().map(|var| var.ty.clone()).collect();

        self.raises = self.raised_type(&full_name(&function.name, class), &function.raises);
        self.raises_several = function.raises.len() > 1;
        self.derefs.clear();
        self.count_of_loops = 0;

        let gives = match (&function.gives, &self.raises) {
            (Type::None, None) => None,
            (ty, None) => Some(owned(ty)),
            (ty, Some(error)) => Some(format!("Result<{}, {error}>", owned(ty))),
        };
        self.result.clone_from(&gives);
        let is_test = function.name.starts_with("test_")
            && class.is_none()
            && function.params.is_empty()
            && function.gives == Type::None;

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
            is_replaced: function.body.iter().any(replaces),
            is_test,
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
        (Role::Param(Mode::Read), ty) if ty.is_slice() => Rep::Slice,
        (Role::Me(_) | Role::Param(Mode::Read) | Role::Item, _) => Rep::Ref,
        (Role::Param(Mode::Take) | Role::Local, _) => Rep::Place,
        (Role::Waiting, _) => Rep::New,
    }
}

/// Whether a `try` in this line gives another value to a variable from before it.
fn replaces(line: &program::Stmt) -> bool {
    /// Whether it, or a line below it, gives such a value.
    fn gives(line: &program::Stmt) -> bool {
        matches!(line.kind, program::StmtKind::Set { is_first: false, .. })
            || line.blocks().into_iter().flatten().any(gives)
    }

    let is_try = matches!(line.kind, program::StmtKind::Try(_));
    is_try && gives(line) || line.blocks().into_iter().flatten().any(replaces)
}
