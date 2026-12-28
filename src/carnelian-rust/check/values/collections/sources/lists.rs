//! Lists of what can be gone through.

use crate::check::checker::Checker;
use crate::program::{Comprehension, Each, Expr, ExprKind, Source};
use crate::syntax::tree::{self, Pattern};
use crate::syntax::write_value;
use crate::types::Type;

impl Checker {
    /// A value as a list: a list itself, or a new one of the items of something else.
    pub fn as_list(&mut self, value: &tree::Expr) -> Expr {
        if let tree::ExprKind::Generator(_) = value.kind {
            return self.value(value);
        }

        let (source, part) = self.source(value);
        let source = match source {
            Source::List(list) => return list,
            other => other,
        };
        let span = value.span;
        let target = Pattern::Name(tree::Name { text: "one".to_owned(), span });

        let (items, element) = self.repeated(part.places(), span, |checker| {
            let items = checker.items(&target, &part);
            let element = items.first().map(|item| checker.local(*item, span));
            let element = element.unwrap_or_else(|| checker.broken_at(span));
            checker.collect(span, Type::List(Box::new(element.ty.clone())), &element);
            (items, element)
        });

        let ty = Type::List(Box::new(element.ty.clone()));
        self.collected(span, ty.clone());
        let each = Each { items, source, conditions: Vec::new() };
        let kind = ExprKind::Comprehension(Box::new(Comprehension { element, each }));
        Expr { kind, ty, span }
    }

    /// Says that something can only be gone through, and gives nothing for it.
    pub fn only_a_source(&mut self, call: &tree::Expr, name: &str) -> (ExprKind, Type) {
        let message = format!("`{name}` gives something to go through, and no list");
        let write = format!("[x for x in {}]", write_value(call));
        self.wrong_type(call.span, message, "make a list of it", write);
        self.broken()
    }
}
