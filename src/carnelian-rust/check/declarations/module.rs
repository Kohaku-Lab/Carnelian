//! A module: first what each function takes and each class holds, then what is in the functions.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::Apis;
use crate::program::Program;
use crate::syntax::tree::{self, Item};

/// The program of a tree, and everything that is wrong with it. It is whole only when nothing is.
/// `apis` says what the crates offer that it takes names from.
pub fn check(module: &tree::Module, apis: &Apis) -> (Program, Vec<Diagnostic>) {
    let mut checker = Checker { apis: apis.clone(), ..Checker::default() };
    module.imports.iter().for_each(|import| checker.import(import));

    // The names of the classes, then what a call can find.
    for item in &module.items {
        checker.class_name(item);
    }
    let heads: Vec<Head> = module.items.iter().map(|item| checker.head(item)).collect();

    for item in &module.items {
        if let Item::Class(class) = item {
            checker.method_heads(class);
        }
    }

    for (item, head) in module.items.iter().zip(&heads) {
        checker.for_python(item, head);
    }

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
    (program, checker.found)
}

impl Checker {
    /// How much is known about what functions do with what they are given.
    fn known(&self) -> [usize; 4] {
        let [keeping, returning] = [self.keeping.len(), self.returning.len()];
        [keeping, returning, self.storing.len(), self.changing.len()]
    }

    /// The classes and functions with what is in them.
    fn bodies(&mut self, module: &tree::Module, heads: &[Head]) -> Program {
        let types = self.taken.keys().filter_map(|name| Some((name, self.taken_type(name)?)));
        let mut program = Program {
            doc: module.doc.clone(),
            imports: types.map(|(name, path)| (name.clone(), path.to_owned())).collect(),
            classes: Vec::new(),
            functions: Vec::new(),
        };

        for (item, head) in module.items.iter().zip(heads) {
            match item {
                Item::Class(class) => program.classes.push(self.class(class, head.clone())),
                Item::Function(function) => {
                    program.functions.push(self.function(function, head.clone(), None));
                }
            }
        }
        program
    }

    /// What a declaration takes and gives. Where two have one name, a use means the first.
    fn head(&mut self, item: &Item) -> Head {
        let head = match item {
            Item::Class(class) => self.class_head(class),
            Item::Function(function) => self.function_head(function),
        };

        let name = item.name();
        if self.heads.contains_key(&name.text) || self.taken.contains_key(&name.text) {
            let message = format!("there is another `{}` above", name.text);
            self.wrong(Kind::Name, name.span, message);
        } else {
            self.heads.insert(name.text.clone(), head.clone());
        }

        head
    }
}
