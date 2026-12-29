//! A module: first what each function takes and each class holds, then what is in the functions.

use std::collections::BTreeMap;

use crate::check::checker::{Checker, Head};
use crate::check::declarations::shaped::{held, joined, kinds, makers, ABOVE};
use crate::check::declarations::Contract;
use crate::check::near::{Exports, Near};
use crate::check::special::says_a_number;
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

    // What `implement` and other classes add to a type stands in it from here on.
    let mut items = joined(&mut checker, module.items.clone());
    held(&mut items);
    kinds(&mut checker, &mut items);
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

    checker.keeps_word(&program);
    plainly(&mut checker.found);
    let exports = checker.exports();
    (program, checker.found, exports)
}

/// Puts mistakes in their order. The lines of a class above stand in the ones below it, too, where its names
/// begin with `above.`: these are said as they were written, and once.
fn plainly(found: &mut Vec<Diagnostic>) {
    for one in found.iter_mut() {
        let repairs = one.repairs.iter_mut().flat_map(|one| [&mut one.means, &mut one.write]);
        for text in repairs.chain([&mut one.message]) {
            *text = text.replace(ABOVE, "");
        }
    }
    found.sort_by_key(|one| one.span.start);
    found.dedup_by(|one, first| one.span == first.span && one.message == first.message);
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
                self.constant(one);
            }
        }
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
            brought: self.brought(),

            consts: Vec::new(),
            traits: Vec::new(),
            added: Vec::new(),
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
                (Item::Implement(one), _) => program.added.extend(self.added(one)),
                (Item::Trait(one), _) => program.traits.push(self.trait_with_lines(one)),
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
            releases: None,
            generics: head.generics.clone(),
            derives: Vec::new(),
            kept: self.kept.get(name).cloned().unwrap_or_default(),
            parent: self.parents.get(name).cloned(),

            fields: head.params.clone(),
            maker: None,
            methods: Vec::new(),
            is_equal: self.has_equal_when_chosen(name),
            says: self.says(name),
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
            derives: Vec::new(),
            kept: self.kept.get(name).cloned().unwrap_or_default(),

            variants: heads
                .iter()
                .map(|(name, head)| Variant {
                    name: name.clone(),
                    parts: head.params.clone(),
                    span: Span::default(),
                })
                .collect(),

            methods: Vec::new(),
            is_equal: self.has_equal_when_chosen(name),
            says: self.says(name),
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
        if matches!(item, Item::Implement(_)) {
            return;
        }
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
