//! Error types and conversions for a file's fallible functions.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::check::{moved, INIT};
use crate::form::rust::ErrorSet;
use crate::homes::name_of;
use crate::layout::{data_name, type_name};
use crate::program::{is_public, Function, Program, Raised};
use crate::types::rust::{choose, error_name, RustKind};
use crate::types::{short, Type};

/// One name for every set in a signature and in the bodies that use it.
#[derive(Default)]
pub struct Errors {
    pub entries: BTreeMap<String, Raised>,
    pub sets: Vec<ErrorSet>,
    pub cleanup: RefCell<BTreeSet<String>>,
    producers: BTreeMap<String, String>,
    needed: RefCell<BTreeSet<(String, String)>>,
}

impl Errors {
    /// The type names of every fallible operation in a file.
    pub fn new(program: &Program) -> Self {
        let (mut errors, mut taken) = Self::callbacks(program);
        for (one, class) in program.all_functions().filter(|(f, _)| f.yields) {
            errors.producer(one, class, &mut taken);
        }
        errors.functions(program, &mut taken);
        errors
    }

    /// Notes the name of the errors of a function that gives an iterator.
    fn producer(&mut self, one: &Function, class: Option<&str>, taken: &mut HashSet<String>) {
        let Type::Iterator(sig) = &one.gives else { return };
        let Some(failure) = sig.failure.as_ref().filter(|_| sig.raises.len() > 1) else { return };
        let Some(set) = self.sets.iter_mut().find(|set| &set.name == failure) else { return };
        let base = error_name(&one.name, class);
        if !one.is_local && &base != failure {
            let alias = choose(&base, RustKind::Type, taken);
            taken.insert(alias.clone());
            set.aliases.push(alias.clone());
            self.producers.insert(name_of(&one.name, class), alias);
        }
    }

    /// The callback enum for each declared set and all occupied Rust type names.
    fn callbacks(program: &Program) -> (Self, HashSet<String>) {
        let mut errors = Self { entries: program.raised.clone(), ..Self::default() };
        let mut taken: HashSet<String> =
            program.classes.iter().map(|c| c.name.rust.clone()).collect();
        taken.insert("ParseError".to_owned());
        taken.extend(program.enums.iter().map(|e| type_name(&e.name)));
        taken.extend(program.traits.iter().map(|t| type_name(&t.name)));

        for (choices, (name, span)) in &program.callback_errors {
            let variants = variants(program, choices);
            let cases = choices.iter().cloned().zip(variants.iter().map(|e| e.0.clone())).collect();
            taken.insert(name.clone());
            errors.entries.insert(name.clone(), Raised { ty: name.clone(), cases });

            errors.sets.push(ErrorSet {
                name: name.clone(),
                aliases: Vec::new(),
                cleanup: false,
                public: true,
                errors: variants,
                span: *span,
                parses: Vec::new(),
                from: Vec::new(),
            });
        }

        (errors, taken)
    }

    /// Each function and its error type, including trait implementations.
    fn functions(&mut self, program: &Program, taken: &mut HashSet<String>) {
        let mut implementations = Vec::new();
        for (function, class) in program.all_functions().filter(|(one, _)| !one.yields) {
            if let Some(trait_name) = &function.contract {
                if Some(trait_name.as_str()) != class && !trait_name.starts_with("::") {
                    implementations.push((
                        name_of(&function.name, class),
                        name_of(&function.name, Some(trait_name)),
                    ));
                    continue;
                }
            }

            if let Some(parent) = inherited(program, function, class) {
                implementations.push((name_of(&function.name, class), parent));
                continue;
            }

            if !function.decorators.is_empty() && function.raises.len() > 1 {
                let mut key = function.raises.clone();
                key.sort();
                if let Some((name, _)) = program.callback_errors.get(&key) {
                    self.entries.insert(name_of(&function.name, class), self.entries[name].clone());
                    continue;
                }
            }

            let info = match function.raises.as_slice() {
                [] => continue,
                [error] => Raised { ty: error_type(program, error), cases: Vec::new() },
                _ => {
                    let set = error_set(program, function, class, taken);

                    let names = set.errors.iter().map(|(case, _)| case.clone());
                    let cases = function.raises.iter().cloned().zip(names).collect();
                    let ty = set.name.clone();
                    taken.insert(ty.clone());
                    self.sets.push(set);
                    Raised { ty, cases }
                }
            };

            self.entries.insert(name_of(&function.name, class), info);
        }

        for (method, contract) in implementations {
            if let Some(raised) = self.entries.get(&contract) {
                self.entries.insert(method, raised.clone());
            }
        }
    }

    /// An error conversion between a decorated function and a foreign wrapper.
    pub fn adapter(&self, name: &str, other: &str, back: bool, history: bool) -> String {
        let here = &self.entries[name];
        let there = self.entries.get(other);
        let (from, to) = if back { (other, here.ty.as_str()) } else { (here.ty.as_str(), other) };
        let parse = if back {
            "crn::ParseError".to_owned()
        } else {
            format!("{}::ParseError", other.rsplit_once("::").map_or("crn", |(path, _)| path))
        };
        let parsed = crate::form::rust::Module::parse_error(&parse, "value", history);
        let Some(there) = there else { return format!("|value| {parsed}") };

        let arms = here.cases.iter().filter_map(|(error, local)| {
            let (_, remote) = there.cases.iter().find(|(e, _)| e == error)?;
            let (a, b) = if back { (remote, local) } else { (local, remote) };
            let value = if error == "ParseError" { &parsed } else { "value" };
            Some(format!("{from}::{a}(value) => {to}::{b}({value})"))
        });
        format!("|error| match error {{ {} }}", arms.collect::<Vec<_>>().join(", "))
    }

    /// Which two local sets can use a direct conversion, without requesting it yet.
    pub fn convertible(&self, source: &str, target: &str) -> Option<(&Raised, &Raised)> {
        let from = self.entries.get(source)?;
        let to = self.entries.get(target)?;
        if from.ty == to.ty || from.cases.is_empty() || from.ty.contains("::") {
            return None;
        }
        if !self.sets.iter().any(|set| set.name == to.ty)
            || !from.cases.iter().all(|case| to.cases.contains(case))
        {
            return None;
        }

        Some((from, to))
    }

    /// A whole error set handed unchanged to another function of this file.
    pub fn conversion(&self, source: &str, target: &str) -> Option<String> {
        let (from, to) = self.convertible(source, target)?;
        self.needed.borrow_mut().insert((to.ty.clone(), from.ty.clone()));
        Some(format!("{}::from", to.ty))
    }

    /// Conversions used by the bodies, once each in source variant order.
    pub fn conversions(&self, sets: &mut [ErrorSet]) {
        for set in sets.iter_mut() {
            set.cleanup = self.cleanup.borrow().contains(&set.name);
        }
        for (to, from) in self.needed.borrow().iter() {
            let Some(source) = self.sets.iter().find(|set| set.name == *from) else { continue };
            if let Some(target) = sets.iter_mut().find(|set| set.name == *to) {
                let variants = source.errors.iter().map(|(case, _)| case.clone()).collect();
                target.from.push((from.clone(), variants));
            }
        }
    }

    /// The error in a function's `Result`, if any.
    pub fn of(&self, function: &Function, class: Option<&str>) -> Option<&str> {
        let key = name_of(&function.name, class);
        self.producers.get(&key).map(String::as_str).or_else(|| self.lookup(&key))
    }

    /// The Rust error type of a function by its qualified name.
    pub fn lookup(&self, full: &str) -> Option<&str> {
        self.entries.get(full).map(|one| one.ty.as_str())
    }

    /// The Rust type of one error.
    pub fn type_of(&self, program: &Program, error: &str) -> String {
        error_type(program, error)
    }

    /// Each error path with the corresponding Rust variant from its defining file.
    pub fn cases(&self, full: &str) -> &[(String, String)] {
        self.entries.get(full).map_or(&[], |one| &one.cases)
    }
}

/// An override has the same error set as the first method of that name in the family.
fn inherited(program: &Program, method: &Function, class: Option<&str>) -> Option<String> {
    if method.raises.len() < 2 || method.receiver.is_none() || method.name == INIT {
        return None;
    }
    let find =
        |path: &str| program.classes.iter().chain(&program.others).find(|c| c.name.path == path);
    let mut parent = find(class?)?.parent.as_deref();
    let mut raised = None;

    while let Some(name) = parent {
        let class = find(name)?;
        if let Some(base) = class.methods.iter().find(|one| one.name == method.name) {
            if base.raises != method.raises {
                break;
            }
            raised = Some(name_of(&base.name, Some(name)));
        }
        parent = class.parent.as_deref();
    }
    raised
}

/// The names exported by another module as seen along the path to it.
pub fn imported_errors(
    path: &str,
    entries: BTreeMap<String, Raised>,
) -> impl Iterator<Item = (String, Raised)> + '_ {
    entries.into_iter().map(move |(name, mut raised)| {
        raised.ty = moved(path, &raised.ty);
        for (ty, _) in &mut raised.cases {
            *ty = moved(path, ty);
        }
        (moved(path, &name), raised)
    })
}

/// An imported error type or the name of a class declared here.
fn error_type(program: &Program, name: &str) -> String {
    match name {
        crate::imports::IGNORED_ERROR => "()".to_owned(),
        "IoError" => "std::io::Error".to_owned(),
        "ParseError" => "crn::ParseError".to_owned(),
        _ => program.imports.get(name).cloned().unwrap_or_else(|| {
            let mut types = program.classes.iter().chain(&program.others);
            match types.find(|one| one.name.path == name) {
                Some(class) => data_name(&class.name),
                None => type_name(name),
            }
        }),
    }
}

/// A name for a function's alternatives, with a distinct variant for each error.
fn error_set(
    program: &Program,
    one: &Function,
    class: Option<&str>,
    taken: &HashSet<String>,
) -> ErrorSet {
    let name = choose(&error_name(&one.name, class), RustKind::Type, taken);
    let is_special = one.name.starts_with("__") && one.name.ends_with("__");
    let is_known = is_special && class.is_none_or(|name| is_public(short(name)));

    ErrorSet {
        public: !one.is_local && (is_public(&one.name) || is_known),
        aliases: Vec::new(),
        cleanup: false,
        name,
        errors: variants(program, &one.raises),
        parses: Vec::new(),
        from: Vec::new(),
        span: one.span,
    }
}

/// A distinct variant for every error identity, including like-named imports.
fn variants(program: &Program, raises: &[String]) -> Vec<(String, String)> {
    let mut used = HashSet::new();
    raises
        .iter()
        .map(|error| {
            let case = choose(short(error), RustKind::Variant, &used);
            used.insert(case.clone());
            (case, error_type(program, error))
        })
        .collect()
}
