//! The sizes of a formatted field, written as digits or given by expressions.

use crate::check::checker::Checker;
use crate::program::{Expr, ExprKind, Spec};
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// The expressions between braces, in the order width, precision.
    pub(super) fn sizes(&mut self, args: &[tree::Expr], spec: &Spec) -> Vec<Expr> {
        let mut sizes = Vec::new();
        for (i, arg) in args.iter().enumerate() {
            let (what, end) =
                if i == 0 && spec.takes_width { ("width", 999) } else { ("precision", 99) };

            let value =
                self.expected(arg, &Type::Int, |ty| format!("the {what} must be an int, not {ty}"));
            if let ExprKind::Int(number) = value.kind {
                if !(0..=end).contains(&number) {
                    let message = format!("the {what} must be 0 to {end}, not {number}");
                    self.wrong_type(arg.span, message, "choose a size in that range", "2".into());
                }
            }
            sizes.push(value);
        }
        sizes
    }
}

/// Reads a nonnegative size or the marker for a computed size.
pub(super) fn size<'a>(
    text: &'a str,
    limit: usize,
    dynamic: &mut bool,
) -> Option<(usize, &'a str)> {
    if let Some(rest) = text.strip_prefix("{}") {
        *dynamic = true;
        return Some((0, rest));
    }

    let rest = text.trim_start_matches(|one: char| one.is_ascii_digit());
    let n = text[..text.len() - rest.len()].parse().ok()?;
    (n < limit).then_some((n, rest))
}
