//! Lists and dicts made from something that is gone through.

use crate::check::checker::Checker;
use crate::check::values::collections::lists::item_of;
use crate::check::values::collections::sources::{Input, Items, Part};
use crate::diagnostics::{Kind, Repair};
use crate::program::{Comprehension, DictComprehension, Each, Expr, ExprKind, Slot, Source, Test};
use crate::source::Span;
use crate::syntax::tree;
use crate::syntax::{write_pattern, write_value};
use crate::types::builtins::Function;
use crate::types::Type;

/// The item shape required by `dict`.
const PAIRS: &str = "`dict` needs a dict or key-value pairs";

/// Iteration, unpacking, filters and the element must all be safe to omit.
fn can_short_circuit(made: &Comprehension) -> bool {
    let each = &made.each;
    let simple = matches!(
        each.source,
        Source::List(_)
            | Source::Range { .. }
            | Source::Chars(_)
            | Source::Set(_)
            | Source::Bytes(..)
            | Source::Keys(_)
            | Source::Values(_)
            | Source::Items(_)
    );

    simple
        && !made.together
        && each.next.is_none()
        && each.bindings.is_empty()
        && !each.slots.iter().any(Slot::has_list)
        && !each.conditions.iter().any(Expr::may_act_or_stop)
        && !made.element.may_act_or_stop()
}

/// Run a call for each item without trying to collect a list of its results.
fn as_loop(one: &tree::Comprehension) -> Repair {
    let mut code = String::new();
    let mut indent = String::new();
    let mut each = Some(&one.each);
    while let Some(clause) = each {
        let target = write_pattern(&clause.target);
        let source = write_value(&clause.source);
        code += &format!("{indent}for {target} in {source}:\n");
        indent += "    ";

        for condition in &clause.conditions {
            code += &format!("{indent}if {}:\n", write_value(condition));
            indent += "    ";
        }
        each = clause.next.as_deref();
    }
    let write = format!("{code}{indent}{}", write_value(&one.element));
    Repair { means: "use a loop".into(), write, edit: None }
}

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
            let element = checker.element_value(&one.element, wanted);
            let no_result = checker.discarded == Some(span)
                && element.ty == Type::None
                && element.does_something();
            let item = wanted.cloned().unwrap_or_else(|| element.ty.clone());
            let element = checker.item(element, &item);

            if no_result {
                checker.found.last_mut().expect("a list needs values").repairs.push(as_loop(one));
            }

            element
        });

        if one.together {
            self.row_cleanup(&element, span);
        }
        let ty = Type::List(Box::new(element.ty.clone()));
        (
            ExprKind::Comprehension(Box::new(Comprehension {
                together: one.together,
                element,
                each,
            })),
            ty,
        )
    }

    /// `{key: value for target in source if condition}`.
    pub fn dict_comprehension(
        &mut self,
        key: &tree::Expr,
        value: &tree::Expr,
        each: &tree::Each,
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        let wanted = match wanted {
            Some(Type::Dict(key, value)) => Some((&**key, &**value)),
            _ => None,
        };

        let (each, (key, value)) = self.each(each, span, |checker| {
            let key = checker.element_value(key, wanted.map(|(key, _)| key));
            let value = checker.element_value(value, wanted.map(|(_, value)| value));
            let key = checker.fit(key, wanted.map_or(&Type::Broken, |(key, _)| key));
            let value = checker.fit(value, wanted.map_or(&Type::Broken, |(_, value)| value));
            (key, value)
        });
        self.pairs(each, key, value, span)
    }

    /// `dict(pairs)` or a shallow copy of an existing dict.
    pub fn new_dict(
        &mut self,
        written: &tree::Expr,
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        if let tree::ExprKind::Generator(one) = &written.kind {
            if let tree::ExprKind::Tuple(parts) = &one.element.kind {
                if let [key, value] = parts.as_slice() {
                    return self.dict_comprehension(key, value, &one.each, wanted, span);
                }
            }
        }

        if let Some((source, part)) = self.known_source(written) {
            return self.dict_from_pairs(source, part, span, written.span);
        }
        let hint = match (&written.kind, wanted) {
            (tree::ExprKind::List(items), Some(Type::Dict(k, v)))
                if items.iter().all(|e| matches!(e.kind, tree::ExprKind::Tuple(_))) =>
            {
                let pair = Type::Tuple(vec![(**k).clone(), (**v).clone()]);
                Some(Type::List(Box::new(pair)))
            }
            _ => None,
        };

        let (source, part) = match self.iteration_input(written, hint.as_ref()) {
            Input::Value(of, _) if matches!(of.ty, Type::Dict(..)) => {
                let ty = of.ty.clone();
                return (ExprKind::Builtin { function: Function::Dict, args: vec![of] }, ty);
            }
            input => input.items(self, written, Some(PAIRS)),
        };
        self.dict_from_pairs(source, part, span, written.span)
    }

    /// Unpacks each key-value pair as in `for key, value in source:`.
    fn dict_from_pairs(
        &mut self,
        source: Source,
        part: Part,
        span: Span,
        argument: Span,
    ) -> (ExprKind, Type) {
        if !part.unpacks(2) {
            if !self.is_said(argument) {
                self.wrong(Kind::Type, argument, PAIRS);
            }
            return self.broken();
        }

        let target = match &part {
            Part::One { .. } => {
                let names = ["key", "value"]
                    .map(|word| tree::Pattern::Name(tree::Name { text: word.to_owned(), span }));
                tree::Pattern::Several(Vec::from(names))
            }
            Part::Several(_) => part.names(span, &mut 0),
        };

        let (Items { vars: items, slots }, (key, value)) =
            self.repeated(part.places(), span, |checker| {
                let items = checker.items(&target, &part);
                let (key, value) = match &part {
                    Part::One { .. } => {
                        (checker.local(items.vars[0], span), checker.local(items.vars[1], span))
                    }

                    Part::Several(parts) => {
                        let mut vars = items.vars.iter().copied();
                        let key = checker.whole_item(&parts[0], &mut vars, span);
                        (key, checker.whole_item(&parts[1], &mut vars, span))
                    }
                };
                (items, (key, value))
            });

        let each =
            Each { items, slots, source, bindings: Vec::new(), conditions: Vec::new(), next: None };
        self.pairs(each, key, value, span)
    }

    /// A dict filled in source order.
    fn pairs(&mut self, each: Each, key: Expr, value: Expr, _span: Span) -> (ExprKind, Type) {
        self.need_key(&key.ty, key.span);

        let ty = dict_of(&key, &value);
        (ExprKind::DictComprehension(Box::new(DictComprehension { key, value, each })), ty)
    }

    /// Generators stop at the deciding item. A list must finish first unless its tail is unobservable.
    pub fn test(&mut self, is_all: bool, value: &tree::Expr, span: Span) -> ExprKind {
        if let tree::ExprKind::Generator(one) = &value.kind {
            let (each, condition) = self.each(&one.each, span, |c| c.condition(&one.element));
            return ExprKind::Test(Box::new(Test { is_all, condition, each }));
        }

        let (source, part) = self.source(value);
        let (each, item) = match source {
            Source::List(Expr { kind: ExprKind::Comprehension(made), .. })
                if can_short_circuit(&made) =>
            {
                (made.each, made.element)
            }
            source => self.every_item(source, &part, value.span),
        };
        let condition = self.truth(item);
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
        let source = self.source(&each.source);
        self.clauses_of(each, span, source, inside)
    }

    /// The remainder of a comprehension after acquiring its outer source.
    pub(super) fn clauses_of<T>(
        &mut self,
        each: &tree::Each,
        span: Span,
        (source, part): (Source, Part),
        inside: &dyn Fn(&mut Self) -> T,
    ) -> (Each, T) {
        let ((items, slots, bindings), conditions, next, made) =
            self.repeated(part.places(), span, |checker| {
                let (Items { vars: items, slots }, bindings) =
                    checker.target_items(&each.target, &part, true);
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
                ((items, slots, bindings), conditions, next, made)
            });

        (Each { items, slots, source, bindings, conditions, next }, made)
    }
}

/// The type of a dict with this key and this value.
fn dict_of(key: &Expr, value: &Expr) -> Type {
    Type::Dict(Box::new(key.ty.clone()), Box::new(value.ty.clone()))
}
