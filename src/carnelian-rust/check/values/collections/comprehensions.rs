//! Lists and dicts made from something that is gone through.

use crate::check::checker::Checker;
use crate::check::sharing::Step;
use crate::check::statements::LOOP;
use crate::check::values::collections::lists::item_of;
use crate::check::values::collections::sources::Items;
use crate::check::values::value::fitted;
use crate::program::{Comprehension, DictComprehension, Each, Expr, ExprKind, Test};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// `[element for target in source if condition]`.
    pub fn comprehension(
        &mut self,
        one: &tree::Comprehension,
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        let wanted = item_of(wanted);
        let (each, element) = self.each(&one.each, span, |checker| {
            let element = checker.value_as(&one.element, wanted);
            let item = wanted.cloned().unwrap_or_else(|| element.ty.clone());
            let element = checker.item(element, &item);
            checker.collect(span, Type::List(Box::new(element.ty.clone())), &element);
            element
        });
        self.each_alone(&each, &[&element]);

        let ty = Type::List(Box::new(element.ty.clone()));
        self.collected(span, ty.clone());
        (ExprKind::Comprehension(Box::new(Comprehension { element, each })), ty)
    }

    /// `{key: value for target in source if condition}`.
    pub fn dict_comprehension(
        &mut self,
        one: &tree::DictComprehension,
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        let wanted = match wanted {
            Some(Type::Dict(key, value)) => Some((&**key, &**value)),
            _ => None,
        };

        let (each, (key, value)) = self.each(&one.each, span, |checker| {
            let key = checker.value(&one.key);
            let value = checker.value_as(&one.value, wanted.map(|(_, value)| value));
            let value = fitted(value, wanted.map_or(&Type::Broken, |(_, value)| value));
            if key.ty.can_change() {
                checker.collect_at(span, dict_of(&key, &value), &Step::Key, &key);
            }
            checker.collect(span, dict_of(&key, &value), &value);
            (key, value)
        });
        self.need_key(&key.ty, key.span);
        self.each_alone(&each, &[&key, &value]);

        let ty = dict_of(&key, &value);
        self.collected(span, ty.clone());
        (ExprKind::DictComprehension(Box::new(DictComprehension { key, value, each })), ty)
    }

    /// Whether `one` holds for all of its items, or for one of them.
    pub fn test(&mut self, is_all: bool, one: &tree::Comprehension, span: Span) -> ExprKind {
        let (each, condition) =
            self.each(&one.each, span, |checker| checker.condition(&one.element));
        self.each_alone(&each, &[&condition]);

        ExprKind::Test(Box::new(Test { is_all, condition, each }))
    }

    /// `for target in source if condition`, and what `inside` makes of each item.
    pub fn each<T>(
        &mut self,
        each: &tree::Each,
        span: Span,
        inside: impl Fn(&mut Self) -> T,
    ) -> (Each, T) {
        self.clauses(each, span, &inside)
    }

    /// Checks the next clause with the preceding variables and conditions in scope.
    fn clauses<T>(
        &mut self,
        each: &tree::Each,
        span: Span,
        inside: &dyn Fn(&mut Self) -> T,
    ) -> (Each, T) {
        let (source, part) = self.source(&each.source);

        let ((items, slots), conditions, next, made) =
            self.repeated(part.places(), span, |checker| {
                let Items { vars: items, slots } = checker.items(&each.target, &part, false);
                let mut conditions: Vec<Expr> = Vec::new();
                for one in &each.conditions {
                    conditions.push(checker.condition(one));
                    checker.assume(one, true);
                }

                let (next, made) = match &each.next {
                    None => (None, inside(checker)),
                    Some(inner) => {
                        let narrower = Span::new(span.start, span.end.saturating_sub(1));
                        let (next, made) = checker.clauses(inner, narrower, inside);
                        (Some(Box::new(next)), made)
                    }
                };
                ((items, slots), conditions, next, made)
            });

        (Each { items, slots, source, conditions, next }, made)
    }

    /// Checks changes to an item against the later clauses and the result.
    pub fn each_alone(&mut self, each: &Each, result: &[&Expr]) {
        for level in each.levels() {
            let mut used = level.next.as_ref().map_or_else(Vec::new, |inner| inner.values());
            used.extend(&level.conditions);
            used.extend_from_slice(result);
            self.items_alone(&level.items, &used, LOOP);
        }
    }
}

/// The type of a dict with this key and this value.
fn dict_of(key: &Expr, value: &Expr) -> Type {
    Type::Dict(Box::new(key.ty.clone()), Box::new(value.ty.clone()))
}
