//! What a class has from the class that it is a kind of.
//!
//! Every class gets a copy of the methods that it does not have itself. A method that calls another one of
//! `self` finds that of the class at hand then, as it does in Python.

use std::collections::BTreeMap;

use crate::check::checker::Checker;
use crate::check::declarations::shaped::above::with_lines_above;
use crate::check::declarations::shaped::making::INIT;
use crate::check::declarations::shaped::rewrite::{rewritten, uses_super};
use crate::check::near::{check_blocked_fields, is_blocked_method, renumber_merged, shift_class};
use crate::diagnostics::Kind;
use crate::source::Span;
use crate::syntax::tree::{Class, Expr, ExprKind, Function, Item, Name, TypeName};
use crate::types::short;

/// Adds to every class what it has from others. Notes which class is a kind of which.
pub fn kinds(checker: &mut Checker, items: &mut [Item]) {
    let mut written: BTreeMap<String, Class> =
        checker.blueprints.iter().map(|(name, one)| (name.clone(), one.class.clone())).collect();
    for item in items.iter() {
        if let Item::Class(class) = item {
            written.insert(class.name.text.clone(), class.clone());
        }
    }

    for item in items {
        let Item::Class(class) = item else {
            continue;
        };
        let line = above(checker, class, &written);
        let Some(parent) = line.first() else {
            continue;
        };

        checker.parents.insert(class.name.text.clone(), parent.name.text.clone());
        let mut owned: Vec<Class> = line.into_iter().cloned().collect();
        for one in &mut owned {
            if let Some(bp) = checker.blueprints.get(&one.name.text) {
                let offset = checker.allocate_copied(bp.source.clone(), class.name.span);
                shift_class(one, offset);
            }
        }
        let refs: Vec<&Class> = owned.iter().collect();
        inherit(checker, class, &refs);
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
        let mut parents =
            here.bases.iter().filter_map(|base| written.get(&checker.full(&base.name.text)));
        let Some(next) = parents.next() else {
            return line;
        };

        // Only the class itself says what is wrong with it.
        if let (Some(other), true) = (parents.next(), line.is_empty()) {
            let (name, one, two) =
                (&class.name.text, short(&next.name.text), short(&other.name.text));
            let message = format!("`{name}` is a kind of one class, and `{two}` is another");
            checker.wrong_type(
                class.name.span,
                message,
                &format!("keep {one}, and share by a trait"),
                format!("trait {two}:"),
            );
        }

        if line.is_empty() && !check_parent(checker, class, next) {
            return Vec::new();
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

/// Checks that the nearest class above is neither a struct nor generic. Returns false when flattening must stop.
fn check_parent(checker: &mut Checker, class: &Class, next: &Class) -> bool {
    let name = short(&next.name.text);
    if next.is_struct {
        let message = format!("`{name}` is a struct, and nothing is a kind of it");
        checker.wrong_type(class.name.span, message, "make it a class", format!("class {name}:"));
    }
    if !next.generics.is_empty() {
        let message = format!("`{name}` leaves a type open, and nothing is a kind of it");
        let write = format!("{}: {name}[...]", name.to_lowercase());
        checker.wrong_type(class.name.span, message, "have one, and call it", write);
        return false;
    }
    true
}

/// Gives a class the constants, fields and methods of those above it.
fn inherit(checker: &mut Checker, class: &mut Class, line: &[&Class]) {
    check_blocked_fields(checker, class, line);
    let mut fields: Vec<_> = line.iter().rev().flat_map(|one| one.fields.clone()).collect();
    fields.append(&mut class.fields);
    class.fields = fields;
    crate::check::declarations::named::inherit_consts(class, line);

    // What a method calls `super()` is the nearest one above the class that has it.
    let mut found: Vec<Function> = Vec::new();
    for mut method in std::mem::take(&mut class.methods) {
        if method.name.text == INIT {
            let (body, inlined) = with_lines_above(checker, method.body, line, 0);
            method.body = body;
            if inlined {
                renumber_merged(checker, &mut method.body, class.name.span);
            }
        }

        needed_above(checker, class.name.span, &method, line, &mut found);
        found.push(with_super(checker, method, line));
    }

    copy_methods(checker, class, line, &mut found);
    found.sort_by_key(|method| method.is_copy);
    class.methods = found;
    add_traits(checker, class, line);
}

/// Copies methods from ancestor classes that `class` did not override.
fn copy_methods(checker: &mut Checker, class: &Class, line: &[&Class], found: &mut Vec<Function>) {
    for (at, one) in line.iter().enumerate() {
        for method in &one.methods {
            if found.iter().any(|own| own.name.text == method.name.text) {
                continue;
            }
            if is_blocked_method(checker, class, one, &method.name.text) {
                continue;
            }

            let mut copy = Function { is_copy: true, ..method.clone() };
            if copy.method_kind == crate::syntax::tree::MethodKind::Class {
                if let Some(gives) = &mut copy.gives {
                    replace_class_type(gives, &one.name.text, &class.name.text);
                }
            }

            if copy.name.text == INIT {
                let (body, inlined) = with_lines_above(checker, copy.body, &line[at + 1..], 0);
                copy.body = body;
                if inlined {
                    renumber_merged(checker, &mut copy.body, class.name.span);
                }
            }
            needed_above(checker, class.name.span, &copy, &line[at + 1..], found);
            found.push(with_super(checker, copy, &line[at + 1..]));
        }
    }
}

/// Copies the traits of ancestor classes onto `class`.
fn add_traits(checker: &Checker, class: &mut Class, line: &[&Class]) {
    let is_there = |base: &TypeName, all: &[TypeName]| {
        let full = checker.full(&base.name.text);
        all.iter().any(|one| checker.full(&one.name.text) == full)
    };
    let is_class = |base: &TypeName| {
        let full = checker.full(&base.name.text);
        line.iter().any(|one| one.name.text == full)
    };

    for base in line.iter().flat_map(|one| one.bases.iter().chain(&one.added)) {
        let all = [class.bases.as_slice(), class.added.as_slice()].concat();
        if !is_class(base) && !is_there(base, &all) {
            class.added.push(base.clone());
        }
    }
}

/// Adds the methods above that a method calls by `super()`, each under a name of its own.
fn needed_above(
    checker: &mut Checker,
    span: Span,
    method: &Function,
    line: &[&Class],
    found: &mut Vec<Function>,
) {
    for called in uses_super(&method.body) {
        if method.method_kind != crate::syntax::tree::MethodKind::Instance {
            continue;
        }
        let Some((at, one, above)) = nearest(&called, line) else {
            continue;
        };

        let reason =
            checker.blueprints.get(&one.name.text).and_then(|bp| bp.blocked.get(&called)).cloned();
        if let Some(reason) = reason {
            let parent = short(&one.name.text);
            let message =
                format!("cannot call `super().{called}` of `{parent}` because it {reason}");
            checker.wrong(Kind::Type, span, message);
            continue;
        }

        let name = name_above(one, &called, line, at);
        if found.iter().any(|own| own.name.text == name) {
            continue;
        }

        let name = Name { text: name, span: above.name.span };
        let above_of = Some(called);
        let copy = Function {
            name,
            is_added: true,
            is_copy: true,
            above_of,
            contract: None,
            ..above.clone()
        };

        needed_above(checker, span, &copy, &line[at + 1..], found);
        found.push(with_super(checker, copy, &line[at + 1..]));
    }
}

/// The nearest class above that has a method, and that method.
fn nearest<'a>(name: &str, line: &[&'a Class]) -> Option<(usize, &'a Class, &'a Function)> {
    line.iter().enumerate().find_map(|(at, one)| {
        Some((at, *one, one.methods.iter().find(|method| method.name.text == name)?))
    })
}

/// The name that a method of a class above has in the classes below it.
fn name_above(class: &Class, method: &str, line: &[&Class], at: usize) -> String {
    let base = short(&class.name.text);
    let mut name = String::from("_");
    for (idx, letter) in base.char_indices() {
        if letter.is_uppercase() && idx > 0 {
            name.push('_');
        }
        name.extend(letter.to_lowercase());
    }

    let dup = line.iter().filter(|one| short(&one.name.text) == base).count() > 1;
    let tail = method.trim_matches('_');
    if dup {
        format!("{name}_{at}_{tail}")
    } else {
        format!("{name}_{tail}")
    }
}

/// The method with `self._gate_passes` for each `super().passes`.
fn with_super(checker: &mut Checker, mut method: Function, line: &[&Class]) -> Function {
    let is_instance = method.method_kind == crate::syntax::tree::MethodKind::Instance;
    rewritten(&mut method.body, &mut |one: &mut Expr| {
        let ExprKind::Attribute { of, name } = &mut one.kind else {
            return;
        };
        if !is_super(of) {
            return;
        }

        // Where nothing above has it, the check says so.
        if let Some((at, class, _)) = nearest(&name.text, line) {
            if !is_instance {
                let parent = short(&class.name.text);
                let message = "`super()` needs an object".to_owned();
                let write = format!("{parent}.{}(...)", name.text);
                checker.wrong_type(of.span, message, "name the parent class", write);
                of.kind = ExprKind::Name(class.name.text.clone());
                return;
            }

            name.text = name_above(class, &name.text, line, at);
            of.kind = ExprKind::Name("self".to_owned());
        }
    });
    method
}

/// Replaces references to `parent` with `child` in the return type of an inherited `@classmethod`.
fn replace_class_type(ty: &mut TypeName, parent: &str, child: &str) {
    if ty.name.text == parent || ty.name.text == short(parent) {
        ty.name.text = child.to_owned();
    }
    ty.args.iter_mut().for_each(|arg| replace_class_type(arg, parent, child));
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
