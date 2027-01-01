//! `range`, `enumerate` and `reversed`.

use crate::check::checker::Checker;
use crate::check::values::collections::sources::Part;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Source};
use crate::syntax::{tree, write_value};
use crate::types::Type;

/// A literal zero stays zero through integer width and bigint conversions.
fn zero(value: &Expr) -> bool {
    match &value.kind {
        ExprKind::Int(0) => true,
        ExprKind::Narrowed(one) | ExprKind::Widened(one) => zero(one),
        ExprKind::Builtin { function: crate::types::builtins::Function::BigInt, args } => {
            matches!(args.as_slice(), [one] if zero(one))
        }
        _ => false,
    }
}

impl Checker {
    /// `range(to)`, `range(from, to)` or `range(from, to, step)`.
    pub(in crate::check::values) fn range(
        &mut self,
        call: &tree::Expr,
        args: &[tree::Arg],
    ) -> (Source, Part) {
        let integer = self.numbers.integer();
        let numbers = args.iter().map(|arg| {
            self.expected(&arg.value, &integer, |given| {
                format!("`range` counts with int, and this is {given}")
            })
        });
        let mut numbers: Vec<Expr> = numbers.collect();

        if numbers.is_empty() || numbers.len() > 3 {
            let message = "`range` takes 1 to 3 values".to_owned();
            let write = "range(from, to, step)".to_owned();
            self.wrong_type(call.span, message, "what it takes", write);
            numbers = vec![self.broken_at(call.span)];
        }

        let step = (numbers.len() == 3).then(|| numbers.remove(2));
        if step.as_ref().is_some_and(zero) {
            self.wrong(Kind::Type, call.span, "with steps of 0 this never ends");
        }
        let from = (numbers.len() == 2)
            .then(|| numbers.remove(0))
            .or_else(|| self.counting_start(&integer, call.span));
        let to = numbers.remove(0);
        let (from, step) = (from.map(Box::new), step.map(Box::new));
        (Source::Range { from, to: Box::new(to), step }, Part::new(integer))
    }

    /// `enumerate(xs)`, `enumerate(xs, from)` or `enumerate(xs, start=from)`.
    pub(in crate::check::values::collections::sources) fn enumerate(
        &mut self,
        call: &tree::Expr,
        args: &[tree::Arg],
    ) -> (Source, Part) {
        let [of, rest @ ..] = args else {
            let message = "`enumerate` takes something to go through".to_owned();
            self.wrong_type(call.span, message, "what it takes", "enumerate(xs)".to_owned());
            return (Source::Zip(vec![], None), Part::new(Type::Broken));
        };
        let (of, part) = self.source(&of.value);

        let integer = self.numbers.integer();
        let from = rest.first().map(|from| {
            self.expected(&from.value, &integer, |given| {
                format!("`enumerate` counts with int, and this is {given}")
            })
        });
        if let [_, more, ..] = rest {
            self.wrong(Kind::Type, more.value.span, "`enumerate` takes no more than 2 values");
        }

        let from = from.or_else(|| self.counting_start(&integer, call.span));
        let part = Part::Several(vec![Part::new(integer), part]);
        (Source::Enumerate { of: Box::new(of), from }, part)
    }

    /// `reversed(xs)`, for a list or a range.
    pub(in crate::check::values::collections::sources) fn reversed(
        &mut self,
        call: &tree::Expr,
        args: &[tree::Arg],
    ) -> (Source, Part) {
        let [of] = args else {
            let message = "`reversed` takes one reversible source".to_owned();
            self.wrong_type(call.span, message, "what it takes", "reversed(xs)".to_owned());
            return (Source::Zip(vec![], None), Part::new(Type::Broken));
        };
        let (source, part) = self.source(&of.value);

        let is_right = match &source {
            Source::List(_)
            | Source::Range { .. }
            | Source::Chars(_)
            | Source::Bytes(..)
            | Source::Keys(_)
            | Source::Values(_)
            | Source::Items(_) => true,
            Source::Zip(parts, _) => parts.is_empty(),
            _ => false,
        };
        if !is_right {
            let message = "`reversed` needs a source with a known order that can be read backwards"
                .to_owned();
            let write = format!("reversed(list({}))", write_value(&of.value));
            self.wrong_type(of.value.span, message, "make a list of it", write);
        }
        (Source::Reversed(Box::new(source)), part)
    }
}
