//! How many values a call has to give.

use crate::check::checker::{Checker, Head};
use crate::program::{Expr, ExprKind};
use crate::source::Span;

impl Checker {
    /// Checks that a call gives every value that is needed, and no more.
    pub(super) fn right_count(
        &mut self,
        name: &str,
        head: &Head,
        count: usize,
        given: &[Option<Expr>],
        span: Span,
    ) {
        let missing = missing(head, given);
        let message = if !missing.is_empty() {
            format!("`{name}` also needs {}", missing.join(" and "))
        } else if count > head.params.len() {
            format!("`{name}` takes {}, and gets {}", many(head.params.len()), many(count))
        } else {
            return;
        };

        let takes = format!("{name}({})", head.written.join(", "));
        self.wrong_type(span, message, "what it takes", takes);
    }

    /// The values, with the default where none is given.
    pub(super) fn with_defaults(
        &mut self,
        head: &Head,
        given: Vec<Option<Expr>>,
        span: Span,
    ) -> Vec<Expr> {
        let params = head.params.iter().zip(given);
        params
            .map(|(param, value)| {
                if let Some(value) = value {
                    return value;
                }
                let Some(default) = &param.default else { return self.broken_at(span) };
                let mut value = default.value.clone();
                if let ExprKind::Call { function, .. } = &value.kind {
                    value.span = span;
                    self.call_effects(&(None, function.clone()), &[], &value.ty, span);
                }
                value
            })
            .collect()
    }
}

/// The names of the parameters that have no value and need one.
pub fn missing(head: &Head, given: &[Option<Expr>]) -> Vec<String> {
    let params = head.params.iter().zip(given);
    params
        .filter(|(param, value)| value.is_none() && param.default.is_none())
        .map(|(param, _)| format!("`{}`", param.name))
        .collect()
}

/// How many values, in words.
pub fn many(count: usize) -> String {
    match count {
        0 => "nothing".to_owned(),
        1 => "1 value".to_owned(),
        _ => format!("{count} values"),
    }
}
