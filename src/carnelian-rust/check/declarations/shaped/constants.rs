//! Constants of classes: what a bare name means in the body of a class, and what a class has from those above.

use std::collections::{HashMap, HashSet};

use crate::check::checker::Checker;
use crate::check::declarations::shaped::above::{above, written_classes};
use crate::source::Span;
use crate::syntax::tree::{visit_expr, Class, Const, Expr, ExprKind, Item, Name, VisitMut};

/// Writes `Class.NAME` for each constant of a class that its body names: in other constants, and in the defaults
/// of fields and parameters.
pub fn constants(checker: &mut Checker, items: &mut [Item]) {
    let written = written_classes(checker, items);
    let of_file = items.iter().filter(|item| matches!(item, Item::Const(_)));
    let of_file: HashSet<String> = of_file.map(|item| item.name().text.clone()).collect();

    for item in items {
        let (line, owner, consts, fields, methods) = match item {
            Item::Class(one) => {
                // `kinds` says what is wrong with the classes above.
                let found = checker.found.len();
                let line = above(checker, one, &written);
                checker.found.truncate(found);
                (line, &one.name, &mut one.consts, &mut one.fields[..], &mut one.methods)
            }

            Item::Enum(one) => {
                (Vec::new(), &one.name, &mut one.consts, &mut [][..], &mut one.methods)
            }
            _ => continue,
        };

        // One from above is there from the beginning, and an own one below its line.
        let from_above =
            line.iter().flat_map(|one| given_on(one)).map(|one| (one.name.text.clone(), 0));
        let own = consts.iter().map(|one| (one.name.text.clone(), one.name.span.start));
        let places: HashMap<String, usize> = from_above.chain(own).collect();

        let from_above = line.iter().flat_map(|one| &one.fields).map(|one| (&one.name, 0));
        let own = fields.iter().map(|one| (&one.name, one.name.span.start));
        let field_places: HashMap<String, usize> =
            from_above.chain(own).map(|(name, place)| (name.text.clone(), place)).collect();

        let params = methods.iter_mut().flat_map(|method| &mut method.params);
        let defaults = fields
            .iter_mut()
            .chain(params)
            .filter_map(|one| Some((one.name.span.start, one.default.as_mut()?)));
        let values = consts.iter_mut().map(|one| (one.name.span.start, &mut one.value));

        for (at, value) in values.chain(defaults) {
            let (places, fields, of_file) = (&places, &field_places, &of_file);
            visit_expr(
                value,
                &mut Named { checker, owner: &owner.text, places, fields, of_file, at },
            );
        }
    }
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

/// Writes the class before each of its constants that a line names, and refuses those that stand below it.
struct Named<'a> {
    checker: &'a mut Checker,
    owner: &'a str,
    places: &'a HashMap<String, usize>,
    fields: &'a HashMap<String, usize>,
    of_file: &'a HashSet<String>,
    at: usize,
}

impl Named<'_> {
    /// Refuses a constant of the file where a field of the class has its name, too.
    fn is_no_field(&mut self, word: &str, span: Span) {
        let is_of_file = self.of_file.contains(word) || self.checker.is_const(word);
        let is_field = self.fields.get(word).is_some_and(|place| *place != self.at);
        if !is_of_file || !is_field {
            return;
        }

        let message = format!("`{word}` could be the one of the file or the field");
        let large = word.to_uppercase();
        let write = match large == word {
            true => format!("{}: ...", word.to_lowercase()),
            false => format!("{large} = ..."),
        };
        self.checker.wrong_type(span, message, "give one of them another name", write);
    }
}

impl VisitMut for Named<'_> {
    fn leave_expr(&mut self, expr: &mut Expr) {
        let ExprKind::Name(word) = &expr.kind else {
            return;
        };
        let Some(place) = self.places.get(word) else {
            return self.is_no_field(&word.clone(), expr.span);
        };

        if *place < self.at {
            *expr = of_class(self.owner, Name { text: word.clone(), span: expr.span });
        } else if *place > self.at {
            let message = format!("`{word}` is defined below this line in `{}`", self.owner);
            let write = format!("{word} = ...");
            self.checker.wrong_type(expr.span, message, "move it above this line", write);
        }
    }
}
