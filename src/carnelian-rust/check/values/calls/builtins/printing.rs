//! A call of print with arguments from an iterable.

use crate::check::checker::Checker;
use crate::check::values::calls::packing::{snapshot, unpacks};
use crate::check::values::collections::Part;
use crate::program::{Comprehension, Expr, ExprKind, Role, Source};
use crate::source::Span;
use crate::syntax::tree::{Arg, Expr as Written, ExprKind as Form};
use crate::types::builtins::{Function, Method};
use crate::types::Type;

impl Checker {
    /// Evaluates each argument once, then joins every value with the chosen separator.
    pub(super) fn print_many(&mut self, args: &[Arg], call: &Written) -> (ExprKind, Type) {
        if !args.iter().any(unpacks) {
            return self.print_call(args, call);
        }
        let count = args.iter().take_while(|arg| arg.name.is_none()).count();
        let (values, options) = args.split_at(count);
        let mut waiting = Vec::new();
        let mut parts = Vec::new();

        for (at, arg) in values.iter().enumerate() {
            let span = arg.value.span;
            let (value, spread) = match &arg.value.kind {
                Form::Unpacked { dict: false, value } => (self.as_list(value), true),
                _ => (self.value(&arg.value), false),
            };

            let value = if spread && at + 1 < args.len() { snapshot(value) } else { value };
            let name = format!("printed{at}");
            let var = self.variable(&name, value.ty.clone(), Role::Waiting, span);
            waiting.push((var, value));
            parts.push(self.printed_part(self.local(var, span), spread));
        }

        let span = call.span;
        let mut sep = literal(" ", span);
        let mut end = literal("\n", span);

        let (kind, _) = self.print_call(options, call);
        if let ExprKind::Builtin { function: Function::PrintWith(first), args } = kind {
            for (at, value) in args.into_iter().enumerate() {
                let name = if (at == 0) == first { "end" } else { "sep" };
                let var = self.variable(name, Type::Str, Role::Waiting, value.span);
                waiting.push((var, value));
                let to = if (at == 0) == first { &mut end } else { &mut sep };
                *to = self.local(var, span);
            }
        }

        let made = joined(parts, sep, end, span);
        let kind = waiting.into_iter().rev().fold(made, |kind, (var, value)| {
            let body = Box::new(Expr { kind, ty: Type::None, span });
            ExprKind::Hold { var, value: Box::new(value), body }
        });
        (kind, Type::None)
    }

    /// The texts of one argument, either one value or all of its items.
    fn printed_part(&mut self, value: Expr, spread: bool) -> Expr {
        let span = value.span;
        let kind = if spread {
            let Type::List(item) = &value.ty else { return self.broken_at(span) };
            let part = Part::of((**item).clone(), &value);
            let (each, element) = self.every_item(Source::List(value), &part, span);
            let element = self.printed_text(element);
            ExprKind::Comprehension(Box::new(Comprehension { together: false, element, each }))
        } else {
            ExprKind::List(vec![self.printed_text(value)])
        };
        Expr { kind, ty: Type::List(Box::new(Type::Str)), span }
    }

    /// Applies the same text conversion as for one argument of print.
    pub(in crate::check) fn printed_text(&mut self, value: Expr) -> Expr {
        let value = self.as_text(crate::check::values::stored_numbers(value));
        self.need_text(&value);
        if value.ty == Type::Str {
            return value;
        }
        let span = value.span;
        let kind = ExprKind::Builtin { function: Function::Str, args: vec![value] };
        Expr { kind, ty: Type::Str, span }
    }
}

/// A literal separator or ending.
fn literal(text: &str, span: Span) -> Expr {
    Expr { kind: ExprKind::Text(text.to_owned()), ty: Type::Str, span }
}

/// A single call with all the texts and the line ending.
fn joined(parts: Vec<Expr>, sep: Expr, end: Expr, span: Span) -> ExprKind {
    let kind = ExprKind::Spread(parts);
    let all = Expr { kind, ty: Type::List(Box::new(Type::Str)), span };
    let kind = ExprKind::Method { method: Method::Join, of: Box::new(sep), args: vec![all] };
    let line = Expr { kind, ty: Type::Str, span };
    let args = vec![line, literal("", span), end];
    ExprKind::Builtin { function: Function::PrintWith(false), args }
}
