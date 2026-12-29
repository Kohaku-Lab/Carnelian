//! Constants of classes: what a bare name means in the body of a class, and what a class has from those above.

use std::collections::HashMap;

use crate::check::checker::Checker;
use crate::check::declarations::shaped::inherit::{above, written_classes};
use crate::syntax::tree::{visit_expr, Class, Const, Expr, ExprKind, Item, Name, VisitMut};

/// Writes `Class.NAME` for each constant of a class that its body names: in other constants, and in the defaults
/// of fields and parameters.
pub fn constants(checker: &mut Checker, items: &mut [Item]) {
    let written = written_classes(checker, items);
    let found = checker.found.len();

    for item in items {
        let (line, owner, consts, fields, methods) = match item {
            Item::Class(one) => {
                let line = above(checker, one, &written);
                (line, &one.name, &mut one.consts, &mut one.fields[..], &mut one.methods)
            }
            Item::Enum(one) => {
                (Vec::new(), &one.name, &mut one.consts, &mut [][..], &mut one.methods)
            }
            _ => continue,
        };

        // One from above is there from the beginning, and an own one below its line.
        let from_above = line.into_iter().flat_map(given_on).map(|one| (one.name.text.clone(), 0));
        let own = consts.iter().map(|one| (one.name.text.clone(), one.name.span.start));
        let places: HashMap<String, usize> = from_above.chain(own).collect();

        let params = methods.iter_mut().flat_map(|method| &mut method.params);
        let defaults = fields
            .iter_mut()
            .chain(params)
            .filter_map(|one| Some((one.name.span.start, one.default.as_mut()?)));
        let values = consts.iter_mut().map(|one| (one.name.span.start, &mut one.value));

        for (at, value) in values.chain(defaults) {
            visit_expr(value, &mut Named { owner: &owner.text, places: &places, at });
        }
    }

    // `kinds` says what is wrong with the classes above.
    checker.found.truncate(found);
}

/// Gives a class the constants above it that it does not have itself, each as the one of its parent.
pub fn inherit_consts(class: &mut Class, line: &[&Class]) {
    let Some(parent) = line.first() else {
        return;
    };
    let own = std::mem::take(&mut class.consts);

    for one in line.iter().flat_map(|above| given_on(above)) {
        let name = &one.name;
        if own.iter().chain(&class.consts).any(|other| other.name.text == name.text) {
            continue;
        }

        let value = of_class(&parent.name.text, name.clone());
        class.consts.push(Const { name: name.clone(), others: Vec::new(), ty: None, value });
    }
    class.consts.extend(own);
}

/// The constants that classes below have, too. A private one stays in its file.
fn given_on(class: &Class) -> impl Iterator<Item = &Const> {
    let is_far = class.name.text.contains("::");
    class.consts.iter().filter(move |one| !is_far || !one.name.text.starts_with('_'))
}

/// `Class.NAME`, where the name stands.
fn of_class(class: &str, name: Name) -> Expr {
    let span = name.span;
    let of = Box::new(Expr { kind: ExprKind::Name(class.to_owned()), span });
    Expr { kind: ExprKind::Attribute { of, name }, span }
}

/// Writes the class before each of its constants that are there at a line.
struct Named<'a> {
    owner: &'a str,
    places: &'a HashMap<String, usize>,
    at: usize,
}

impl VisitMut for Named<'_> {
    fn leave_expr(&mut self, expr: &mut Expr) {
        let ExprKind::Name(word) = &expr.kind else {
            return;
        };
        if self.places.get(word).is_some_and(|place| *place < self.at) {
            *expr = of_class(self.owner, Name { text: word.clone(), span: expr.span });
        }
    }
}
