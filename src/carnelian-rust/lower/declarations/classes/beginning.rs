//! What the fields of an object begin with.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper};
use crate::lower::stepped::{is_shared, shared};
use crate::program::{self, by_steps};

impl Lowerer<'_> {
    /// What a field begins with. A function that works it out gives a pointer already.
    pub fn first_value(&mut self, value: &program::Expr, boxed: bool) -> Expr {
        if let program::ExprKind::Own(inner) = &value.kind {
            let made = self.box_arg(inner, boxed);
            let line = self.line(value.span);
            return match inner.kind {
                program::ExprKind::Call { .. } => self.help(Helper::TakeShared, vec![made, line]),
                _ => made,
            };
        }

        let made = self.box_arg(value, boxed);
        let is_given = matches!(value.kind, program::ExprKind::Call { .. });
        match by_steps() && is_shared(&value.ty) && !is_given {
            true => shared(made),
            false => made,
        }
    }

    /// What each field of a class begins with, if the program can make one without a word. Then Rust can, too.
    pub fn defaults(&mut self, one: &program::Class) -> Option<Vec<Expr>> {
        if one.maker.is_some() || one.is_error || !one.generics.is_empty() {
            return None;
        }

        let hidden = if one.ordered_fields() { Vec::new() } else { one.hidden() };
        let shown = one.fields.iter().enumerate().filter(|(at, _)| !hidden.contains(at));
        let defaults: Option<Vec<_>> =
            shown.map(|(_, field)| Some((&field.default.as_ref()?.value, field.boxed))).collect();
        let defaults = defaults.filter(|all| !all.is_empty())?;

        let before = self.copies.len();
        let args = defaults.into_iter().map(|(value, boxed)| self.first_value(value, boxed));
        let args = args.collect();

        for copy in &mut self.copies[before..] {
            copy.span = one.span;
        }
        Some(args)
    }
}
