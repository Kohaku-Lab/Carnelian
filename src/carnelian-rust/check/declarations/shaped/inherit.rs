//! What a class has from the class that it is a kind of.
//!
//! Every class gets a copy of the methods that it does not have itself. A method that calls another one of
//! `self` finds that of the class at hand then, as it does in Python.

use std::collections::BTreeMap;

use crate::check::checker::Checker;
use crate::check::declarations::shaped::above::with_lines_above;
use crate::check::declarations::shaped::making::INIT;
use crate::check::declarations::shaped::rewrite::{rewritten, uses_super};
use crate::diagnostics::Kind;
use crate::syntax::tree::{Class, Expr, ExprKind, Function, Item, Name, TypeName};

/// Adds to every class what it has from others. Notes which class is a kind of which.
pub fn kinds(checker: &mut Checker, items: &mut [Item]) {
    let written: BTreeMap<String, Class> = items
        .iter()
        .filter_map(|item| match item {
            Item::Class(class) => Some((class.name.text.clone(), class.clone())),
            _ => None,
        })
        .collect();

    for item in items {
        let Item::Class(class) = item else {
            continue;
        };
        let line = above(checker, class, &written);
        if let Some(parent) = line.first() {
            checker.parents.insert(class.name.text.clone(), parent.name.text.clone());
            inherit(checker, class, &line);
        }
    }
}

/// The classes that a class is a kind of, the nearest first.
fn above<'a>(
    checker: &mut Checker,
    class: &Class,
    written: &'a BTreeMap<String, Class>,
) -> Vec<&'a Class> {
    let mut line: Vec<&Class> = Vec::new();
    let mut here = class;

    loop {
        let mut parents = here.bases.iter().filter_map(|base| written.get(&base.name.text));
        let Some(next) = parents.next() else {
            return line;
        };

        // Only the class itself says what is wrong with it.
        if let (Some(other), true) = (parents.next(), line.is_empty()) {
            let (name, one) = (&class.name.text, &next.name.text);
            let message =
                format!("`{name}` is a kind of one class, and `{}` is another", other.name.text);
            let write = format!("trait {}:", other.name.text);

            checker.wrong_type(
                class.name.span,
                message,
                &format!("keep {one}, and share by a trait"),
                write,
            );
        }

        if next.is_struct && line.is_empty() {
            let message = format!("`{}` is a struct, and nothing is a kind of it", next.name.text);
            let write = format!("class {}:", next.name.text);
            checker.wrong_type(class.name.span, message, "make it a class", write);
        }

        let is_circle = next.name.text == class.name.text
            || line.iter().any(|one| one.name.text == next.name.text);
        if is_circle {
            let message = format!("`{}` would be a kind of itself", class.name.text);
            checker.wrong(Kind::Type, class.name.span, message);
            return Vec::new();
        }
        line.push(next);
        here = next;
    }
}

/// Gives a class the fields and the methods of those above it.
fn inherit(checker: &mut Checker, class: &mut Class, line: &[&Class]) {
    let mut fields: Vec<_> = line.iter().rev().flat_map(|one| one.fields.clone()).collect();
    fields.append(&mut class.fields);
    class.fields = fields;

    // What a method calls `super()` is the nearest one above the class that has it.
    let mut found: Vec<Function> = Vec::new();
    for mut method in std::mem::take(&mut class.methods) {
        if method.name.text == INIT {
            method.body = with_lines_above(checker, method.body, line);
        }
        needed_above(&method, line, &mut found);
        found.push(with_super(method, line));
    }

    for (at, one) in line.iter().enumerate() {
        for method in &one.methods {
            if found.iter().any(|own| own.name.text == method.name.text) {
                continue;
            }

            let mut copy = Function { is_copy: true, ..method.clone() };
            if copy.name.text == INIT {
                copy.body = with_lines_above(checker, copy.body, &line[at + 1..]);
            }
            needed_above(&copy, &line[at + 1..], &mut found);
            found.push(with_super(copy, &line[at + 1..]));
        }
    }

    found.sort_by_key(|method| method.is_copy);
    class.methods = found;

    // It has the traits of those above, too.
    let is_there =
        |base: &TypeName, all: &[TypeName]| all.iter().any(|one| one.name.text == base.name.text);
    let is_class = |base: &TypeName| line.iter().any(|one| one.name.text == base.name.text);
    for base in line.iter().flat_map(|one| one.bases.iter().chain(&one.added)) {
        let all = [class.bases.as_slice(), class.added.as_slice()].concat();
        if !is_class(base) && !is_there(base, &all) {
            class.added.push(base.clone());
        }
    }
}

/// Adds the methods above that a method calls by `super()`, each under a name of its own.
fn needed_above(method: &Function, line: &[&Class], found: &mut Vec<Function>) {
    for called in uses_super(&method.body) {
        let Some((at, one, above)) = nearest(&called, line) else {
            continue;
        };
        let name = name_above(one, &called);
        if found.iter().any(|own| own.name.text == name) {
            continue;
        }

        let name = Name { text: name, span: above.name.span };
        let copy =
            Function { name, is_added: true, is_copy: true, contract: None, ..above.clone() };
        needed_above(&copy, &line[at + 1..], found);
        found.push(with_super(copy, &line[at + 1..]));
    }
}

/// The nearest class above that has a method, and that method.
fn nearest<'a>(name: &str, line: &[&'a Class]) -> Option<(usize, &'a Class, &'a Function)> {
    line.iter().enumerate().find_map(|(at, one)| {
        let method = one.methods.iter().find(|method| method.name.text == name)?;
        Some((at, *one, method))
    })
}

/// The name that a method of a class above has in the classes below it.
fn name_above(class: &Class, method: &str) -> String {
    let mut name = String::from("_");
    for (at, letter) in class.name.text.char_indices() {
        if letter.is_uppercase() && at > 0 {
            name.push('_');
        }
        name.extend(letter.to_lowercase());
    }
    format!("{name}_{}", method.trim_matches('_'))
}

/// The method with `self._gate_passes` for each `super().passes`.
fn with_super(mut method: Function, line: &[&Class]) -> Function {
    rewritten(&mut method.body, &mut |one: &mut Expr| {
        let ExprKind::Attribute { of, name } = &mut one.kind else {
            return;
        };
        if !is_super(of) {
            return;
        }

        // Where nothing above has it, the check says so.
        if let Some((_, class, _)) = nearest(&name.text, line) {
            name.text = name_above(class, &name.text);
            of.kind = ExprKind::Name("self".to_owned());
        }
    });
    method
}

/// Whether a value is `super()`.
pub fn is_super(value: &Expr) -> bool {
    match &value.kind {
        ExprKind::Call { callee, args } => {
            args.is_empty() && matches!(&callee.kind, ExprKind::Name(name) if name == "super")
        }
        _ => false,
    }
}
