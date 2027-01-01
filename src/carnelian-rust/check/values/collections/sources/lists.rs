//! Lists of what can be gone through.

use crate::check::checker::Checker;
use crate::check::values::calls::widened;
use crate::check::values::collections::sources::{Input, Items, Part};
use crate::program::{Comprehension, Each, Expr, ExprKind, Source, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::Type;

impl Checker {
    /// A value as a list: a list itself, or a new one of the items of something else.
    pub fn as_list(&mut self, value: &tree::Expr) -> Expr {
        self.read_items(value, None)
    }

    /// What a one-pass consumer reads, including any item conversions it requires.
    pub fn read_items(&mut self, value: &tree::Expr, wanted: Option<&Type>) -> Expr {
        self.items_for(value, wanted, |_| false)
    }

    /// Some consumers have a direct operation for a checked collection, not just its items.
    pub fn items_for(
        &mut self,
        value: &tree::Expr,
        wanted: Option<&Type>,
        direct: impl FnOnce(&Type) -> bool,
    ) -> Expr {
        let wanted = wanted.filter(|ty| matches!(ty, Type::List(item) if **item != Type::Broken));
        if let tree::ExprKind::Generator(one) = &value.kind {
            let span = value.span;
            let (kind, ty) = self.comprehension(one, wanted, span);
            return Expr { kind, ty, span };
        }

        let (source, part) = if let Some(known) = self.walk_only(value) {
            known
        } else {
            match self.iteration_input(value, wanted) {
                Input::Value(of, _) if direct(&of.ty) => return of,
                input => input.fitted(self, value, None, wanted),
            }
        };

        let source = match source {
            Source::List(list)
                if list.ty == Type::Broken || wanted.is_none_or(|ty| ty.takes(&list.ty)) =>
            {
                return list
            }
            other => other,
        };

        let span = value.span;
        let (each, element) = self.every_item(source, &part, span);
        let element = match wanted {
            Some(Type::List(item)) => self.item(element, item),
            _ => element,
        };
        if element.ty == Type::Broken {
            return self.broken_at(span);
        }

        let ty = Type::List(Box::new(element.ty.clone()));
        let kind =
            ExprKind::Comprehension(Box::new(Comprehension { together: false, element, each }));
        Expr { kind, ty, span }
    }

    /// A list of numbers with only so much room, as one of ints or floats.
    pub fn all_widened(&mut self, list: Expr) -> Expr {
        let Type::List(item) = &list.ty else {
            return list;
        };
        if item.widened() == &**item {
            return list;
        }

        let (part, span) = (Part::of((**item).clone(), &list), list.span);
        let (each, element) = self.every_item(Source::List(list), &part, span);
        let element = widened(element);
        let ty = Type::List(Box::new(element.ty.clone()));

        Expr {
            kind: ExprKind::Comprehension(Box::new(Comprehension {
                together: false,
                element,
                each,
            })),
            ty,
            span,
        }
    }

    /// Everything that a source gives, one by one, for a collection that is made at `span`.
    pub fn every_item(&mut self, source: Source, part: &Part, span: Span) -> (Each, Expr) {
        let target = part.names(span, &mut 0);

        let (items, element) = self.repeated(part.places(), span, |checker| {
            let items = checker.items(&target, part);
            let mut vars = items.vars.iter().copied();
            let element = checker.whole_item(part, &mut vars, span);
            (items, element)
        });
        let Items { vars: items, slots } = items;
        (
            Each { items, slots, source, bindings: Vec::new(), conditions: Vec::new(), next: None },
            element,
        )
    }

    /// An item as one value: a tuple, where it is several values side by side.
    pub fn whole_item(
        &mut self,
        part: &Part,
        vars: &mut dyn Iterator<Item = VarId>,
        span: Span,
    ) -> Expr {
        let parts = match part {
            Part::One { .. } => {
                return match vars.next() {
                    Some(var) => self.local(var, span),
                    None => self.broken_at(span),
                };
            }
            Part::Several(parts) => parts,
        };

        let mut inner = Vec::new();
        for part in parts {
            inner.push(self.whole_item(part, vars, span));
        }
        let ty = Type::Tuple(inner.iter().map(|one| one.ty.clone()).collect());
        Expr { kind: ExprKind::Tuple(inner), ty, span }
    }

    /// Says that something can only be gone through, and gives nothing for it.
    pub fn only_a_source(&mut self, call: &tree::Expr, name: &str) -> (ExprKind, Type) {
        let message = format!("`{name}` gives something to go through, and no list");
        let write = format!("[x for x in {}]", write_value(call));
        self.wrong_type(call.span, message, "make a list of it", write);
        self.broken()
    }
}
