//! A module: first what each function takes and each class holds, then what is in the functions.

use std::sync::Arc;

use crate::check::checker::{Checker, Head};
use crate::check::declarations::shaped::{held, joined, kinds, makers, shown, ABOVE};
use crate::check::declarations::Contract;
use crate::check::near::{without_near_paths, Exports, Near, BUILTIN};
use crate::check::special::says_a_number;
use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::Apis;
use crate::program::{CopiedSpan, Program};
use crate::source::SourceFile;
use crate::syntax::tree::{self, Item, Origin};
use crate::types::Type;

/// The program of a tree, and everything that is wrong with it. It is whole only when nothing is.
/// `apis` says what the crates offer that it takes names from, and `near` what other files do. Gives what
/// this file offers, too.
pub fn check(
    module: &tree::Module,
    file: &SourceFile,
    apis: &Apis,
    near: &Near,
) -> (Program, Vec<Diagnostic>, Exports) {
    let own_source = Arc::new(file.clone());
    let mut checker =
        Checker { apis: apis.clone(), own_source: Some(own_source.clone()), ..Checker::default() };
    let (from_near, from_crates): (Vec<&tree::Import>, Vec<&tree::Import>) =
        module.imports.iter().partition(|one| one.origin != Origin::Rust || one.is_own());

    // Without what another file has, every line that uses it would be a mistake, too.
    from_near.into_iter().for_each(|import| checker.import_near(import, near));
    if !checker.found.is_empty() {
        return (Program::default(), checker.found, Exports::default());
    }
    from_crates.into_iter().for_each(|import| checker.import(import));

    // What `implement` and other classes add to a type stands in it from here on.
    let mut items = checker.separate_constants(&module.items);
    shown(&mut checker, &mut items, &module.exports);
    let mut items = joined(&mut checker, items);
    held(&mut items);
    checker.resolve_class_const_scopes(&mut items);

    checker.own_blueprints = items
        .iter()
        .filter_map(|item| match item {
            Item::Class(class) => Some(class.clone()),
            _ => None,
        })
        .collect();
    kinds(&mut checker, &mut items);
    checker.resolve_inherited_const_scopes(&mut items);
    makers(&mut checker, &mut items);
    let module = &tree::Module { items, ..module.clone() };

    let heads = checker.all_heads(module);

    // What is in them. What a result may hold is known only after its function was read, so all of
    // them are read again until that says nothing new.
    let found = checker.found.len();
    let program = loop {
        let known = checker.known();
        checker.found.truncate(found);

        let program = checker.bodies(module, &heads);
        if checker.known() == known {
            break program;
        }
    };

    checker.decorators(module);
    checker.keeps_word(&program);
    plainly(&mut checker.found, &checker.copied_spans, &file.name);
    let exports = checker.exports(own_source);
    (program, checker.found, exports)
}

/// Puts mistakes in their order. The lines of a class above stand in the ones below it, too, where its names
/// begin with `above.`: these are said as they were written, and once.
fn plainly(found: &mut Vec<Diagnostic>, copied: &[CopiedSpan], own_name: &str) {
    for one in found.iter_mut() {
        if let Some(entry) = copied.iter().find(|entry| entry.resolve(one.span).is_some()) {
            if let Some((source, orig)) = entry.resolve(one.span) {
                if source.name == own_name {
                    one.span = orig;
                } else {
                    let line = source.place(orig.start).line;
                    one.span = entry.class_span();
                    one.message = format!("{} (from {}:{line})", one.message, source.name);
                }
            }
        }

        let repairs = one.repairs.iter_mut().flat_map(|one| [&mut one.means, &mut one.write]);
        for text in repairs.chain([&mut one.message]) {
            *text = without_near_paths(&without_above(text).replace(BUILTIN, ""));
        }
    }
    found.sort_by_key(|one| one.span.start);
    found.dedup_by(|one, first| one.span == first.span && one.message == first.message);
}

/// Removes `above.` and `above.0.` prefixes from a diagnostic text.
fn without_above(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(ABOVE) {
        out.push_str(&rest[..at]);
        rest = &rest[at + ABOVE.len()..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 && rest.as_bytes().get(digits) == Some(&b'.') {
            rest = &rest[digits + 1..];
        }
    }
    out.push_str(rest);
    out
}

impl Checker {
    /// What the types are, and what each function takes and gives.
    fn all_heads(&mut self, module: &tree::Module) -> Vec<Option<Head>> {
        // The names of the types, then what a call can find.
        for item in &module.items {
            self.is_first(item);
            self.class_name(item);
            self.hashed.extend(says_a_number(item).map(|one| one.name.text.clone()));
            if let Item::Trait(one) = item {
                self.free_for_a_type(&one.name);
                self.traits.insert(one.name.text.clone(), Contract::first(one));
            }
        }

        for item in &module.items {
            if let Item::Class(one) = item {
                let open = self.type_params(&one.generics);
                self.is_simple_enough(one);
                self.open_classes.insert(one.name.text.clone(), open);
            }
        }
        self.type_names(&module.items);

        let heads = self.heads_of_items(module);
        self.what_types_have(module);
        for (item, head) in module.items.iter().zip(&heads) {
            self.for_python(item, head.as_ref());
            self.finds_an_equal(item);
            self.shows_no_private_type(item);
        }
        heads
    }

    /// What can be called, and what the values of the whole file are.
    fn heads_of_items(&mut self, module: &tree::Module) -> Vec<Option<Head>> {
        // Values of the whole file may be ones of an enum, and defaults may be such values.
        for item in &module.items {
            if let Item::Enum(one) = item {
                self.enum_heads(one);
            }
        }

        for item in &module.items {
            if let Item::Const(one) = item {
                self.constructor_heads(&one.value, module);
                self.constant(one);
            }
        }
        for item in &module.items {
            let consts = match item {
                Item::Class(one) => &one.consts,
                Item::Enum(one) => &one.consts,
                _ => continue,
            };
            consts.iter().for_each(|one| self.constructor_heads(&one.value, module));
        }
        self.all_class_constants(&module.items);

        let heads: Vec<Option<Head>> = module.items.iter().map(|item| self.head(item)).collect();

        for item in &module.items {
            match item {
                Item::Trait(one) => self.contract(one),
                Item::Class(one) => {
                    let open = self.open_classes[&one.name.text].clone();
                    self.with_open(&open, |checker| {
                        checker.method_heads(&one.name, &one.fields, &one.methods);
                    });
                }
                Item::Enum(one) => self.method_heads(&one.name, &[], &one.methods),

                Item::Alias(one) => {
                    self.type_of(&one.ty);
                }
                Item::Implement(one) => self.implements_far(one),
                _ => {}
            }
        }
        heads
    }

    /// Which traits each type has, and what `with` does with it.
    fn what_types_have(&mut self, module: &tree::Module) {
        for item in &module.items {
            match item {
                Item::Class(one) => self.enters(&one.name.text, &one.methods),
                Item::Enum(one) => self.enters(&one.name.text, &one.methods),
                _ => {}
            }
        }

        // Which types have which traits is known only with the methods of all.
        for item in &module.items {
            match item {
                Item::Class(one) => {
                    let bases = [one.bases.as_slice(), one.added.as_slice()].concat();
                    self.has_traits(&one.name, &bases, &one.methods);
                }
                Item::Enum(one) => self.has_traits(&one.name, &one.contracts, &one.methods),
                Item::Implement(one) => self.has_traits_far(one),
                _ => {}
            }
        }
    }

    /// How much is known about what functions do with what they are given.
    fn known(&self) -> [usize; 3] {
        let given = self.keeping.len() + self.returning.len() + self.doubling.len();
        [given, self.storing.len(), self.changing.len()]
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
            any_classes: self.any_classes.clone(),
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

                (Item::Enum(one), _) => program.enums.push(self.enumeration(one)),
                (Item::Implement(one), _) => program.added.extend(self.added(one)),
                (Item::Trait(one), _) => program.traits.push(self.trait_with_lines(one)),
                (Item::Const(one), _) => {
                    program.consts.extend(self.consts.get(&one.name.text).cloned());
                }
                _ => {}
            }
        }

        program.tests_types = self.tests_types;
        program
    }

    /// Checks that no two declarations have one name. A use means the first.
    fn is_first(&mut self, item: &Item) {
        let name = item.name();
        if matches!(item, Item::Implement(_)) {
            return;
        }
        if !self.declared.insert(name.text.clone()) || self.taken.contains_key(&name.text) {
            let message = format!("there is another `{}` above", name.text);
            self.wrong(Kind::Name, name.span, message);
        }
    }

    /// Registers the class constructors used in a constant after all preceding defaults are known.
    fn constructor_heads(&mut self, value: &tree::Expr, module: &tree::Module) {
        value.walk(&mut |node| {
            let tree::ExprKind::Call { callee, .. } = &node.kind else { return };
            let tree::ExprKind::Name(name) = &callee.kind else { return };
            if self.heads.contains_key(name) || !self.classes.contains(name) {
                return;
            }

            if let Some(item) = module.items.iter().find(|item| item.name().text == *name) {
                self.head(item);
            }
        });
    }

    /// What a class or a function takes and gives.
    fn head(&mut self, item: &Item) -> Option<Head> {
        let head = match item {
            Item::Class(class) if self.heads.contains_key(&class.name.text) => {
                return self.heads.get(&class.name.text).cloned();
            }
            Item::Class(class) => self.class_head(class),
            Item::Function(function) => self.function_head(function),
            _ => return None,
        };

        let name = item.name().text.clone();
        self.heads.entry(name).or_insert_with(|| head.clone());
        Some(head)
    }
}
