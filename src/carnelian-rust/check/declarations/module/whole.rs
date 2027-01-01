//! The check of a module from its first line to its last.

use std::sync::Arc;

use crate::check::checker::{Checker, Head};
use crate::check::declarations::module::said::plainly;
use crate::check::declarations::shaped::{constants, held, joined, kinds, makers, shown};
use crate::check::near::{Exports, Near};
use crate::diagnostics::Diagnostic;
use crate::imports::{Apis, PointerBytes};
use crate::program::{handed, placed, Ask, Needs, Program};
use crate::source::SourceFile;
use crate::syntax::tree::{self, Item, Origin};
use crate::types::{Numbers, Type};

/// The program of a tree, and everything that is wrong with it. It is whole only when nothing is.
/// `apis` says what the crates offer that it takes names from, and `near` what other files do. Gives what
/// this file offers, too.
pub fn check(
    module: &tree::Module,
    file: &SourceFile,
    apis: &Apis,
    near: &Near,
) -> (Program, Vec<Diagnostic>, Exports) {
    check_target(module, file, apis, near, PointerBytes::default(), Numbers::default())
}

/// Checks a file against the platform that its imports use.
pub fn check_target(
    module: &tree::Module,
    file: &SourceFile,
    apis: &Apis,
    near: &Near,
    pointer_bytes: PointerBytes,
    numbers: Numbers,
) -> (Program, Vec<Diagnostic>, Exports) {
    let mut checker = Checker {
        apis: apis.clone(),
        own_source: Arc::new(file.clone()),
        pointer_bytes,
        numbers,
        ..Checker::default()
    };

    let (from_near, from_crates): (Vec<&tree::Import>, Vec<&tree::Import>) =
        module.imports.iter().partition(|one| one.origin != Origin::Rust || one.is_own());

    from_near.into_iter().for_each(|import| checker.import_near(import, near));
    from_crates.into_iter().for_each(|import| checker.import(import));
    if !checker.found.is_empty() {
        checker.missing_imports(&module.imports);
    }

    // A missing part of an imported class leaves the module without a complete set of declarations.
    let Some(items) = checker.whole_items(module) else {
        plainly(&mut checker.found, &checker.copied_spans, &file.name);
        return (Program::default(), checker.found, Exports::default());
    };
    let module = &tree::Module { items, ..module.clone() };
    let mut program = checker.settle_bodies(module);

    checker.note_originals(&mut program);
    checker.check_initializers(&program);
    checker.async_functions(&program);
    checker.python_threads(&mut program);
    checker.decorators(module);
    checker.synthetic_names_in_rust(module, &program);
    checker.none_is_told_apart();
    plainly(&mut checker.found, &checker.copied_spans, &file.name);
    let exports = checker.exports();

    checker.shown_errors(&mut program);

    checker.note_asks(&program);
    program.asks = std::mem::take(&mut checker.kinds.asked);
    checker.note_shown_families();
    program.records = checker.records;
    program.serde_collections = checker.serde_collections;
    program.shown = checker.repr_classes;
    (program.shown_args, program.compared_args) = (checker.shown_args, checker.compared_args);
    (program, checker.found, exports)
}

impl Checker {
    /// The checked bodies once callback handoffs and results have settled.
    fn settle_bodies(&mut self, module: &tree::Module) -> Program {
        let mut heads = self.all_heads(module);
        let (found, given) = (self.found.len(), self.given_none.len());
        loop {
            let known = self.known();
            self.found.truncate(found);
            self.given_none.truncate(given);

            self.needed_whole.clear();
            let mut program = self.bodies(module, &heads);
            let refined =
                self.handler_heads(module, &mut heads) || self.transfer_heads(module, &mut heads);
            if !refined && !self.closing_errors(&mut program) && self.known() == known {
                return program;
            }
        }
    }

    /// The fields needed to display an error without a message of its own.
    fn shown_errors(&mut self, program: &mut Program) {
        self.named_errors(program);
        for class in program.classes.iter().filter(|c| c.is_error && !c.says.text) {
            let single_message = class.fields.len() == 1 && class.fields[0].name == "message";
            if !class.fields.is_empty()
                && !single_message
                && class.fields.iter().all(|f| self.can_show(&f.ty))
            {
                class.fields.iter().for_each(|f| self.note_shown(&f.ty, class.span));
            }
        }
    }

    /// Finds out whether somebody asks for the `repr` of an error, and which have another one than their text.
    fn named_errors(&mut self, program: &mut Program) {
        let is_error = |ty: &Type| ty.has(&|one| matches!(one, Type::Class(of, _) if of.is_error));
        let fields = program.classes.iter().flat_map(|one| &one.fields);
        let parts = program.enums.iter().flat_map(|one| &one.variants).flat_map(|one| &one.parts);
        let is_inside = fields.chain(parts).any(|one| is_error(&one.ty));

        let mut asked = self.kinds.asked.wanted.keys().filter(|(_, ask)| *ask == Ask::Shown);
        let is_asked = asked.any(|(name, _)| self.errors.contains(name));
        let mut errors = program.classes.iter().filter(|one| one.is_error);
        program.needs.says_errors = is_inside || is_asked || errors.any(|one| one.says.repr);

        let all = program.classes.iter_mut().chain(&mut program.others);
        for class in all.filter(|one| one.is_error && !one.says.repr) {
            let is_message = matches!(&class.fields[..], [one] if one.name == "message");
            let is_other = class.says.text || is_message;
            program.needs.silent_errors |= is_other;
            class.says.named = is_other && class.fields.iter().all(|one| self.has_repr(&one.ty));
        }
    }

    /// The declarations, each with what `implement` and the classes above add to it.
    fn whole_items(&mut self, module: &tree::Module) -> Option<Vec<Item>> {
        let mut items = self.separate_constants(&module.items);
        shown(self, &mut items, &module.exports);
        let mut items = joined(self, items);
        held(&mut items);
        constants(self, &mut items);

        let classes = items.iter().filter_map(|item| match item {
            Item::Class(class) => Some(class.clone()),
            _ => None,
        });
        self.own_blueprints = classes.collect();

        self.defaults(&mut items);
        kinds(self, &mut items)?;
        makers(self, &mut items);
        Some(items)
    }

    /// The errors from crates that can cross thread boundaries as causes.
    fn note_portable_errors(&self, program: &mut Program) {
        for (name, path) in &program.imports {
            if self.portable_error(path) {
                program.causes.portable.extend([name.clone(), path.clone()]);
            }
        }
    }

    /// How much is known about which open types functions copy, and which they ask for None.
    fn known(&self) -> usize {
        let all = self.copied_types.values().chain(self.asks_none.values());
        all.map(|types| types.len()).sum()
    }

    /// The classes and functions with what is in them.
    fn bodies(&mut self, module: &tree::Module, heads: &[Option<Head>]) -> Program {
        let types = self.taken.keys().filter_map(|name| Some((name, self.taken_type(name)?)));
        let mut program = Program {
            doc: module.doc.clone(),
            imports: types.map(|(name, path)| (name.clone(), path.to_owned())).collect(),
            others: self.others(),
            other_enums: self.other_enums(),
            brought: self.brought(),
            copied: self.copied_spans.clone(),
            ..Program::default()
        };

        for (item, head) in module.items.iter().zip(heads) {
            match (item, head) {
                (Item::Class(class), Some(head)) => {
                    program.classes.push(self.class(class, head.clone()));
                }
                (Item::Function(function), Some(head)) => {
                    program.functions.push(self.function(function, head.clone(), None));
                }

                (Item::Alias(one), _) if one.distinct => {
                    if let Some(Type::Distinct(name, base)) =
                        self.renamed_type(&one.name.text, one.name.span)
                    {
                        program.distinct.push((name, *base));
                    }
                }

                (Item::Alias(one), _) => {
                    if let Some(union) = self.type_of(&one.ty).union() {
                        let names = program.union_names.entry(union.name.clone()).or_default();
                        names.push(one.name.text.clone());
                    }
                }

                (Item::Enum(one), _) => program.enums.push(self.enumeration(one)),
                (Item::Implement(one), _) => program.added.extend(self.added(one)),
                (Item::Trait(one), _) => program.traits.push(self.trait_with_lines(one)),
                (Item::Const(c), _) => {
                    program.consts.extend(self.consts.get(&c.name.text).cloned())
                }
                _ => {}
            }
        }

        self.local_functions(&mut program);
        self.complete_program(&mut program);
        program
    }

    /// What all the declarations in this file require.
    fn complete_program(&self, program: &mut Program) {
        program.callback_errors.clone_from(&self.callback_errors);
        program.enums.extend(self.union_enums());
        program.needs = self.brings(program);
        self.note_portable_errors(program);
    }

    /// What the other files of the project have to bring along for this one.
    fn brings(&self, program: &Program) -> Needs {
        Needs {
            tests_types: self.tests_types,
            contexts: program
                .all_functions()
                .any(|(f, _)| f.name == "__exit__" && !f.raises.is_empty()),

            copies_deeply: !self.copied_types.is_empty(),
            goes_round: program.has_rounds(),
            owns_objects: self.owns_objects,
            goes_to_python: program.needs.goes_to_python,
            placed: placed(program),
            handed: handed(program),
            ..Needs::default()
        }
    }
}
