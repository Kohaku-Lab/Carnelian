//! A module: first what each function takes and each class holds, then what is in the functions.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::Program;
use crate::syntax::tree::{self, Item};

/// The program of a tree, and everything that is wrong with it. It is whole only when nothing is.
pub fn check(module: &tree::Module) -> (Program, Vec<Diagnostic>) {
    let mut checker = Checker::default();

    // The names of the classes, then what a call can find.
    for item in &module.items {
        checker.class_name(item);
    }
    let heads: Vec<Head> = module.items.iter().map(|item| checker.head(item)).collect();

    // What is in them.
    let mut program = Program { classes: Vec::new(), functions: Vec::new() };
    for (item, head) in module.items.iter().zip(heads) {
        match item {
            Item::Class(class) => program.classes.push(checker.class(class, head)),
            Item::Function(function) => program.functions.push(checker.function(function, head)),
        }
    }

    checker.found.sort_by_key(|one| one.span.start);
    (program, checker.found)
}

impl Checker {
    /// What a declaration takes and gives. Where two have one name, a use means the first.
    fn head(&mut self, item: &Item) -> Head {
        let head = match item {
            Item::Class(class) => self.class_head(class),
            Item::Function(function) => self.function_head(function),
        };

        let name = item.name();
        if self.heads.contains_key(&name.text) {
            let message = format!("there is another `{}` above", name.text);
            self.wrong(Kind::Name, name.span, message);
        } else {
            self.heads.insert(name.text.clone(), head.clone());
        }

        head
    }
}
