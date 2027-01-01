//! The classes that a class is a kind of.

use std::collections::BTreeMap;

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::syntax::tree::{Class, Item, Name};
use crate::types::short;

/// The classes of this file and of others as they are written, by name.
pub fn written_classes(checker: &Checker, items: &[Item]) -> BTreeMap<String, Class> {
    let far = checker.blueprints.values().map(|one| &one.class);
    let own = items.iter().filter_map(|item| match item {
        Item::Class(class) => Some(class),
        _ => None,
    });
    far.chain(own).map(|class| (class.name.text.clone(), class.clone())).collect()
}

/// Says that a class is a kind of two, where one of them is an error of Python.
fn one_above(checker: &mut Checker, class: &Class, written: &BTreeMap<String, Class>) {
    let is_python = |name: &&Name| checker.python_error(&name.text).is_some();
    let is_class = |name: &&Name| written.contains_key(&checker.full(&name.text));

    let names = class.bases.iter().map(|base| &base.name);
    let kinds: Vec<&Name> = names.filter(|name| is_python(name) || is_class(name)).collect();
    let [one, two, ..] = kinds[..] else { return };
    if !kinds.iter().any(is_python) {
        return;
    }

    let message =
        format!("`{}` is a kind of one class, and `{}` is another", class.name.text, two.text);
    let write = format!("class {}({}):", class.name.text, one.text);
    checker.wrong_type(class.name.span, message, "keep one", write);
}

/// The classes that a class is a kind of, the nearest first.
pub fn above<'a>(
    checker: &mut Checker,
    class: &Class,
    written: &'a BTreeMap<String, Class>,
) -> Vec<&'a Class> {
    one_above(checker, class, written);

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
