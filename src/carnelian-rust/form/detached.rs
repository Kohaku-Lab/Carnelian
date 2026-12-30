//! The part of a file that runs without Python's GIL.

use std::collections::HashSet;

use crate::form::declarations::Errors;
use crate::form::rust::{Detached, Entry, EntryParam, Failure, Module};
use crate::form::whole::module;
use crate::layout;
use crate::program::{containers, Class, Detaching, Enum, Function, Program};
use crate::source::SourceFile;

/// The functions of a file that let go of the GIL, if it has some.
pub fn detached(program: &Program, file: &SourceFile, stands_alone: bool) -> Option<Box<Detached>> {
    let asked: Vec<&Function> = program.functions.iter().filter(|one| one.detaches).collect();
    if asked.is_empty() {
        return None;
    }

    let detaching = Detaching::new(program);
    let copied: HashSet<String> =
        asked.iter().flat_map(|one| detaching.copied(&one.name)).collect();
    let errors = Errors::new(program);
    let entries = asked.iter().map(|one| entry(one, copied.contains(&one.name), &errors));

    Some(Box::new(Detached {
        entries: entries.collect(),
        module: copies(&module(&narrow(program, &copied), file, stands_alone), &copied),
    }))
}

/// The same program for one thread. What a copy only names stands outside, and stays there.
fn narrow(program: &Program, copied: &HashSet<String>) -> Program {
    let mut one = program.clone();
    one.needs.goes_to_python = false;
    for function in &mut one.functions {
        function.detaches = false;
        if !copied.contains(&function.name) {
            function.body.clear();
            function.vars.clear();
        }
    }

    one.library.clear();
    one.consts.clear();
    one.traits.clear();
    one.added.clear();

    for class in &mut one.classes {
        *class = Class {
            fields: Vec::new(),
            maker: None,
            methods: Vec::new(),
            consts: Vec::new(),
            ..class.clone()
        };
    }

    for of in &mut one.enums {
        *of = Enum { methods: Vec::new(), consts: Vec::new(), ..of.clone() };
    }

    one
}

/// Only the copied functions, with what these need.
fn copies(whole: &Module, copied: &HashSet<String>) -> Module {
    let functions = whole.functions.iter().filter(|one| copied.contains(&one.written));
    let functions = functions.cloned().map(|mut one| {
        one.public = true;
        one
    });
    let functions: Vec<_> = functions.collect();

    // A set of errors stands in the signature of each function that may raise it.
    let sets = whole.error_sets.iter().filter(|set| {
        let error = format!(", {}>", set.name);
        functions.iter().any(|one| one.gives.as_ref().is_some_and(|gives| gives.ends_with(&error)))
    });

    Module {
        missing: whole.missing.clone(),
        pointers: whole.pointers,
        // They stand in `detached::inside`.
        depth: 2,
        stands_alone: whole.stands_alone,
        uses: whole.uses.clone(),
        shown_distinct: whole.shown_distinct.clone(),
        needs: whole.needs.clone(),

        error_sets: sets.cloned().collect(),
        functions,
        parses: whole.parses.clone(),
        helpers: whole.helpers.clone(),
        copied: whole.copied.clone(),
        ..Module::default()
    }
}

/// The function that Python calls.
fn entry(one: &Function, is_copied: bool, errors: &Errors) -> Entry {
    let params = one.params.iter().map(|arg| EntryParam {
        name: layout::name(&arg.name),
        ty: arg.ty.clone(),
        mode: arg.mode,
        is_view: arg.is_view,
        is_lent: layout::parameter(arg).starts_with('&'),
    });

    let gives = one.gives_own.as_deref().unwrap_or(&one.gives);
    let taken: usize = one.params.iter().map(|arg| containers(&arg.ty)).sum();
    let fails = errors.lookup(&one.name).map(|ty| Failure {
        ty: ty.to_owned(),
        cases: match errors.cases(&one.name) {
            [] => one.raises.iter().map(|error| (error.clone(), String::new())).collect(),
            cases => cases.to_vec(),
        },
    });

    Entry {
        name: layout::name(&one.name),
        written: one.name.clone(),
        is_copied,
        params: params.collect(),
        gives: gives.clone(),
        gives_own: one.gives_own.is_some(),
        fails,
        tells: containers(gives) > 0 && containers(gives) + taken > 1,
        span: one.span,
    }
}
