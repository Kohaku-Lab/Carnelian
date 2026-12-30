//! A program, from its values to its functions.

use std::collections::{BTreeMap, BTreeSet};

use crate::form::rust::{Enum, ErrorSet, Helper, Module, Pointers, Record, Standard, Struct};
use crate::lower::declarations::Lowerer;
use crate::lower::names::{handle_name, type_name};
use crate::lower::types::owned;
use crate::program::{self, Program};
use crate::source::SourceFile;

/// The Rust of a program that has no mistake. It `stands_alone` when nobody keeps the `.crn` file.
pub fn lower(program: &Program, file: &SourceFile, stands_alone: bool) -> Module {
    let mut lowerer = Lowerer::new(program, file, stands_alone);
    let consts = program.consts.iter().map(|one| lowerer.constant(one)).collect();
    let mut enums: Vec<Enum> = program.enums.iter().map(|one| lowerer.enumeration(one)).collect();
    let mut structs: Vec<_> = program.classes.iter().map(|c| lowerer.mapped(c, program)).collect();
    let contracts = program.traits.iter().map(|one| lowerer.contract(one)).collect();
    let kinds = lowerer.kinds(program);
    let added = program.added.iter().map(|one| lowerer.added(one)).collect();
    let mut functions: Vec<_> =
        program.functions.iter().map(|f| lowerer.function(f, None)).collect();

    // What follows is about other files, too, whose copies are not those of this one.
    let (copies, scans) = (lowerer.copies_so_far(), lowerer.scans_so_far());
    let error_sets = error_sets(&mut lowerer, program);

    mark_shown(&mut structs, &mut enums, program, &mut lowerer);
    let (shown_structs, shown_enums) = lowerer.shown_of_others(program);
    let (distinct, python) = (scalars(&mut lowerer, program), lowerer.python(program));

    Module {
        pointers: Pointers::Spelled,
        detached: None,
        stands_alone,
        library: library(program, stands_alone),
        doc: program.doc.clone(),
        shows: lowerer.shows(program),
        uses: imports(&lowerer, program),
        distinct,
        callbacks: super::callbacks::aliases(&mut functions, &mut structs, &file.text),
        python,
        shown_distinct: lowerer.shown.distinct,

        consts,
        contracts,
        added,
        kinds,
        parents: program.needs.tests_types.then(|| parents(program)),
        needs: program.needs,
        structs,
        enums,
        shown_structs,
        shown_enums,

        error_sets,
        functions,
        parses: lowerer.parses.into_iter().collect(),
        helpers: with_rounds(lowerer.helpers, program.needs.goes_round),
        clones: lowerer.clones,
        copies,
        scans,
        copied: lowerer.copied,
    }
}

/// The types for the errors of functions that raise several.
fn error_sets(lowerer: &mut Lowerer, program: &Program) -> Vec<ErrorSet> {
    let all = program.all_functions();
    all.filter_map(|(one, class)| lowerer.error_set(one, class)).collect()
}

/// The helpers, with the one that writes an object once if objects may be in themselves.
fn with_rounds(mut helpers: BTreeSet<Helper>, goes_round: bool) -> BTreeSet<Helper> {
    if goes_round && helpers.remove(&Helper::ReprShared) {
        helpers.insert(Helper::ReprRound);
    }
    helpers
}

/// Imported traits and optional collection support needed by this module.
fn imports(lowerer: &Lowerer<'_>, program: &Program) -> Vec<String> {
    let serde = program.serde_collections.then(|| "carnelian_std::serde".to_owned());
    lowerer.uses.iter().cloned().chain(serde).collect()
}

/// Names the nearest visible parent of each local and imported class from this file.
fn parents(program: &Program) -> BTreeMap<String, String> {
    let all: Vec<&program::Class> = program.classes.iter().chain(&program.others).collect();
    let visible =
        |name: &str| !name.contains("::") || program::is_public(crate::types::short(name));

    all.iter()
        .filter_map(|class| {
            let mut next = class.parent.as_deref();

            while let Some(name) = next {
                let parent = all.iter().find(|one| one.name.path == name)?;
                if visible(name) {
                    return Some((handle_name(&class.name), handle_name(&parent.name)));
                }
                next = parent.parent.as_deref();
            }
            None
        })
        .collect()
}

/// Marks the structs and enums that the program writes as text.
fn mark_shown(
    structs: &mut [Struct],
    enums: &mut [Enum],
    program: &Program,
    lowerer: &mut Lowerer<'_>,
) {
    if program::by_steps() {
        program.shown_args.iter().for_each(|ty| lowerer.is_shown(ty));
    }
    for class in &program.classes {
        if program.shown.contains(&class.name.path) && class.generics.is_empty() {
            lowerer.is_shown(&crate::types::Type::Class(class.name.clone(), Vec::new()));
        }
    }

    for (one, class) in structs.iter_mut().zip(&program.classes) {
        one.is_shown = lowerer.shown.types.contains(&class.name.path);
        one.is_cross_shown = program.shown.contains(&class.name.path);
    }

    for (one, written) in enums.iter_mut().zip(&program.enums) {
        one.is_shown = lowerer.shown.types.contains(&written.name);
        one.record = Record::for_type(program, &written.name);
        if let Some(union) = &mut one.union {
            if let Some(names) = program.union_names.get(&written.name) {
                union.aliases = names.iter().map(|name| type_name(name)).collect();
            }
        }
    }
}

/// The Rust name, representation and visibility of each distinct scalar.
fn scalars(lowerer: &mut Lowerer<'_>, program: &Program) -> Vec<(String, String, bool)> {
    program
        .distinct
        .iter()
        .map(|(name, base)| {
            if !base.is_key() {
                lowerer.needs(Helper::FloatText);
            }
            (type_name(name), owned(base), program::is_public(name))
        })
        .collect()
}

/// The Rust of each standard library module the program needs.
fn library(program: &Program, stands_alone: bool) -> BTreeMap<String, Standard> {
    program
        .library
        .iter()
        .map(|(path, one)| {
            let (standard, file) = one.as_ref();
            let mut module = lower(standard, file, stands_alone);

            // A union in a public signature is the same type on both sides of the call.
            for (item, made) in standard.enums.iter().zip(&mut module.enums) {
                let Some(union) = &mut made.union else { continue };
                if program.enums.iter().any(|other| other.ty == item.ty) {
                    let depth = path.split('/').count() + 1;
                    union.from = Some(vec!["super"; depth].join("::"));
                }
            }
            (path.clone(), Standard::Defined(Box::new((module, file.clone()))))
        })
        .collect()
}

impl Lowerer<'_> {
    /// The helpers that have a name outside of these: an error that a function gives.
    fn shows(&mut self, program: &Program) -> Vec<&'static str> {
        let gives = |one: &program::Function| one.raises.iter().any(|error| error == "ParseError");
        if !program.all_functions().any(|(one, _)| gives(one)) {
            return Vec::new();
        }
        self.needs(Helper::ParseError);
        vec!["ParseError"]
    }

    /// What another file declares and this one writes as text, by a rule of its own.
    fn shown_of_others(&mut self, program: &Program) -> (Vec<Struct>, Vec<Enum>) {
        let structs = program.others.iter().filter_map(|one| {
            let is_shown = self.shown.types.contains(&one.name.path);
            is_shown.then(|| self.class(one))
        });
        let structs = structs.collect();

        let enums = program.other_enums.iter().filter_map(|one| {
            let is_shown = self.shown.types.contains(&one.name);
            is_shown.then(|| self.enumeration(one))
        });
        (structs, enums.collect())
    }
}
