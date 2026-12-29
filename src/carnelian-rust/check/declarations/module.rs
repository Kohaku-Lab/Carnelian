//! A module: first what each function takes and each class holds, then what is in the functions.

use std::collections::BTreeMap;

use crate::check::checker::{Checker, Head};
use crate::check::near::{Exports, Near};
use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::Apis;
use crate::program::{Class, Enum, Program, Variant};
use crate::source::Span;
use crate::syntax::tree::{self, Item, Origin};

/// The program of a tree, and everything that is wrong with it. It is whole only when nothing is.
/// `apis` says what the crates offer that it takes names from, and `near` what other files do. Gives what
/// this file offers, too.
pub fn check(
    module: &tree::Module,
    apis: &Apis,
    near: &Near,
) -> (Program, Vec<Diagnostic>, Exports) {
    let mut checker = Checker { apis: apis.clone(), ..Checker::default() };
    let (from_near, from_crates): (Vec<&tree::Import>, Vec<&tree::Import>) =
        module.imports.iter().partition(|import| matches!(import.origin, Origin::Near(_)));

    // Without what another file has, every line that uses it would be a mistake, too.
    from_near.into_iter().for_each(|import| checker.import_near(import, near));
    if !checker.found.is_empty() {
        return (Program::default(), checker.found, Exports::default());
    }
    from_crates.into_iter().for_each(|import| checker.import(import));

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

    checker.found.sort_by_key(|one| one.span.start);
    let exports = checker.exports();
    (program, checker.found, exports)
}

impl Checker {
    /// What the types are, and what each function takes and gives.
    fn all_heads(&mut self, module: &tree::Module) -> Vec<Option<Head>> {
        // The names of the types, then what a call can find.
        for item in &module.items {
            self.is_first(item);
            self.class_name(item);
        }
        self.type_names(&module.items);

        // Values of the whole file may be ones of an enum, and defaults may be such values.
        for item in &module.items {
            if let Item::Enum(one) = item {
                self.enum_heads(one);
            }
        }
        for item in &module.items {
            if let Item::Const(one) = item {
                self.constant(one);
            }
        }
        let heads: Vec<Option<Head>> = module.items.iter().map(|item| self.head(item)).collect();

        for item in &module.items {
            match item {
                Item::Class(one) => self.method_heads(&one.name, &one.fields, &one.methods),
                Item::Enum(one) => self.method_heads(&one.name, &[], &one.methods),
                Item::Alias(one) => {
                    self.type_of(&one.ty);
                }
                _ => {}
            }
        }

        for (item, head) in module.items.iter().zip(&heads) {
            self.for_python(item, head.as_ref());
        }
        heads
    }

    /// How much is known about what functions do with what they are given.
    fn known(&self) -> [usize; 4] {
        let [keeping, returning] = [self.keeping.len(), self.returning.len()];
        [keeping, returning, self.storing.len(), self.changing.len()]
    }

    /// The classes and functions with what is in them.
    fn bodies(&mut self, module: &tree::Module, heads: &[Option<Head>]) -> Program {
        let types = self.taken.keys().filter_map(|name| Some((name, self.taken_type(name)?)));
        let mut program = Program {
            doc: module.doc.clone(),
            imports: types.map(|(name, path)| (name.clone(), path.to_owned())).collect(),
            others: self.others(),
            other_enums: self.other_enums(),
            sets: BTreeMap::new(),
            consts: Vec::new(),
            classes: Vec::new(),
            enums: Vec::new(),
            functions: Vec::new(),
        };

        for (item, head) in module.items.iter().zip(heads) {
            match (item, head) {
                (Item::Class(class), Some(head)) => {
                    program.classes.push(self.class(class, head.clone()));
                }
                (Item::Function(function), Some(head)) => {
                    program.functions.push(self.function(function, head.clone(), None));
                }

                (Item::Enum(one), _) => program.enums.push(self.enumeration(one)),
                (Item::Const(one), _) => {
                    program.consts.extend(self.consts.get(&one.name.text).cloned());
                }
                _ => {}
            }
        }

        program
    }

    /// The classes of other files that are known here.
    fn others(&self) -> Vec<Class> {
        let all = self.classes.iter().filter(|name| name.contains("::"));
        let all = all.filter_map(|name| Some((name, self.heads.get(name)?)));
        let made = all.map(|(name, head)| Class {
            name: name.clone(),
            doc: None,
            is_error: head.is_error,
            is_python: self.pythons.contains(name),
            fields: head.params.clone(),
            methods: Vec::new(),
            span: Span::default(),
        });

        let mut made: Vec<Class> = made.collect();
        made.sort_by(|one, other| one.name.cmp(&other.name));
        made
    }

    /// The enums of other files that are known here.
    fn other_enums(&self) -> Vec<Enum> {
        let all = self.variants.iter().filter(|(name, _)| name.contains("::"));
        let made = all.map(|(name, heads)| Enum {
            name: name.clone(),
            doc: None,
            is_python: self.pythons.contains(name),

            variants: heads
                .iter()
                .map(|(name, head)| Variant {
                    name: name.clone(),
                    parts: head.params.clone(),
                    span: Span::default(),
                })
                .collect(),
            methods: Vec::new(),
            ty: self.own_type(name),
            span: Span::default(),
        });

        let mut made: Vec<Enum> = made.collect();
        made.sort_by(|one, other| one.name.cmp(&other.name));
        made
    }

    /// Checks that no two declarations have one name. A use means the first.
    fn is_first(&mut self, item: &Item) {
        let name = item.name();
        if !self.declared.insert(name.text.clone()) || self.taken.contains_key(&name.text) {
            let message = format!("there is another `{}` above", name.text);
            self.wrong(Kind::Name, name.span, message);
        }
    }

    /// What a class or a function takes and gives.
    fn head(&mut self, item: &Item) -> Option<Head> {
        let head = match item {
            Item::Class(class) => self.class_head(class),
            Item::Function(function) => self.function_head(function),
            _ => return None,
        };

        let name = item.name().text.clone();
        self.heads.entry(name).or_insert_with(|| head.clone());
        Some(head)
    }
}
