//! What a class has from the class that it is a kind of.
//!
//! Every class gets a copy of the methods that it does not have itself. A method that calls another one of
//! `self` finds that of the class at hand then, as it does in Python.

use crate::check::checker::Checker;
use crate::check::declarations::shaped::above::{above, with_lines_above, written_classes};
use crate::check::declarations::shaped::constants::inherit_consts;
use crate::check::declarations::shaped::making::INIT;
use crate::check::declarations::shaped::rewrite::{rewritten, uses_super};
use crate::check::near::{check_blocked_fields, is_blocked_method, renumber_merged, shift_class};
use crate::diagnostics::Kind;
use crate::source::Span;
use crate::syntax::tree::{
    Class, Expr, ExprKind, Function, Item, Mode, Name, Param, Passing, TypeForm, TypeName,
};
use crate::types::builtins::PYTHON_ERRORS;
use crate::types::short;

/// Adds to every class what it has from others. Notes which class is a kind of which.
pub fn kinds(checker: &mut Checker, items: &mut [Item]) -> Option<()> {
    checker.errors_of_python(items);
    let written = written_classes(checker, items);
    for item in items {
        let Item::Class(class) = item else {
            continue;
        };
        let line = above(checker, class, &written);
        let Some(parent) = line.first() else {
            continue;
        };

        check_blocked_fields(checker, class, &line)?;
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
    Some(())
}

/// Gives a class the constants, fields and methods of those above it.
fn inherit(checker: &mut Checker, class: &mut Class, line: &[&Class]) {
    let mut fields: Vec<_> = line.iter().rev().flat_map(|one| one.fields.clone()).collect();
    fields.append(&mut class.fields);
    class.fields = with_message(checker, class, line, fields);
    inherit_consts(class, line);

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

        open_again(checker, &method, line);
        needed_above(checker, class.name.span, &method, line, &mut found);
        found.push(with_super(checker, method, line));
    }

    copy_methods(checker, class, line, &mut found);
    found.sort_by_key(|method| method.is_copy);
    class.methods = found;
    add_traits(checker, class, line);
}

/// The fields of a class. An error below one without fields has the message of that one before its own.
fn with_message(
    checker: &Checker,
    class: &Class,
    line: &[&Class],
    mut fields: Vec<Param>,
) -> Vec<Param> {
    // That of another file has the name of an error of Python only where it means that.
    let is_far = |top: &Class| {
        let mut names = top.bases.iter().map(|base| &*base.name.text);
        let family = |name| crate::types::builtins::family(name).is_some();
        top.name.text.contains("::")
            && names.any(|name| family(name) || PYTHON_ERRORS.contains(&name))
    };

    let is_python = |top: &Class| checker.above_errors.contains_key(&top.name.text) || is_far(top);
    let is_plain =
        |top: &&&Class| (checker.is_error(&top.bases) || is_python(top)) && top.fields.is_empty();
    if line.last().filter(is_plain).is_none() || fields.is_empty() {
        return fields;
    }

    // A value without a default stands before those that have one.
    let span = class.name.span;
    let is_needed = fields.iter().any(|field| field.default.is_none());
    let none = Expr { kind: ExprKind::Text(String::new()), span };
    let ty = TypeName {
        form: TypeForm::Named,
        name: Name { text: "str".to_owned(), span },
        args: Vec::new(),
        or_none: false,
        is_view: false,
        is_own: false,
    };

    let message = Param {
        mode: Mode::Read,
        passing: Passing::Either,
        name: Name { text: "message".to_owned(), span },
        ty,
        default: (!is_needed).then_some(none),
    };

    fields.insert(0, message);
    fields
}

/// Says that a method with open types is done in one way only, as nobody can ask an object for it.
fn open_again(checker: &mut Checker, method: &Function, line: &[&Class]) {
    if method.name.text == INIT {
        return;
    }
    let Some((_, above, one)) = nearest(&method.name.text, line) else { return };
    if one.generics.is_empty() && method.generics.is_empty() {
        return;
    }

    let (name, above) = (&method.name.text, short(&above.name.text));
    let message = format!(
        "`{name}` of `{above}` leaves a type open, and cannot be done in another way below"
    );
    let write = format!("def my_{name}(self, ...):");
    checker.wrong_type(method.name.span, message, "use another name", write);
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
        if !method.method_kind.on_instance() {
            continue;
        }
        let Some((at, one, above)) = nearest(&called, line) else {
            continue;
        };

        if let Some(reason) = checker.blocked(&one.name.text, &called) {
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
    let is_instance = method.method_kind.on_instance();
    rewritten(&mut method.body, &mut |one: &mut Expr| {
        let ExprKind::Attribute { of, name } = &mut one.kind else {
            return;
        };
        if !of.is_super() {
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
