//! Dicts that are written out, and their entries.

use crate::check::checker::Checker;
use crate::check::values::collections::lists::common;
use crate::check::values::fitting::fitted;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// `{key: value}`.
    pub fn dict(
        &mut self,
        entries: &[(tree::Expr, tree::Expr)],
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        let wanted = match wanted {
            Some(Type::Dict(key, value)) => Some(((**key).clone(), (**value).clone())),
            _ => None,
        };

        let inner = wanted.as_ref().map(|(_, value)| value);
        let (mut keys, mut values) = (Vec::new(), Vec::new());
        for (key, value) in entries {
            keys.push(self.value(key));
            values.push(self.value_as(value, inner));
        }

        if self.missing_value(&keys, "dict") || self.missing_value(&values, "dict") {
            return self.broken();
        }
        let first = common(&keys).zip(common(&values));
        let Some((key, value)) = wanted.or(first) else {
            let message = "nothing says what this dict holds".to_owned();
            let write = "d: dict[str, int] = {}".to_owned();
            self.wrong_type(span, message, "say it with the name", write);
            let missing = Box::new(Type::Broken);
            return (ExprKind::Broken, Type::Dict(missing.clone(), missing));
        };
        self.need_key(&key, span);

        let entries = keys.into_iter().zip(values);
        let entries = entries
            .map(|(one, held)| {
                (self.entry(one, &key, "the keys are"), self.entry(held, &value, "the dict holds"))
            })
            .collect();
        (ExprKind::Dict(entries), Type::Dict(Box::new(key), Box::new(value)))
    }

    /// A key or a value of a dict, where `wanted` belongs. `what` begins the message.
    fn entry(&mut self, value: Expr, wanted: &Type, what: &str) -> Expr {
        let value = self.as_function(fitted(value, wanted), wanted);
        if *wanted == Type::Broken || wanted.takes(&value.ty) && value.ty != Type::None {
            return value;
        }

        let message = if *wanted == Type::None {
            "a dict needs a value here".to_owned()
        } else {
            format!("{what} {wanted}, and this is {}", value.ty)
        };
        self.wrong(Kind::Type, value.span, message);
        self.broken_at(value.span)
    }

    /// `of[key]`, where `of` is a dict.
    pub fn at_key(&mut self, of: Expr, key: &tree::Expr) -> (ExprKind, Type) {
        let Type::Dict(wanted, value) = of.ty.clone() else {
            return self.broken();
        };

        let key = self
            .expected(key, &wanted, |given| format!("the keys are {wanted}, and this is {given}"));
        self.infer_member(&of, &key);
        (ExprKind::Entry { of: Box::new(of), key: Box::new(key) }, *value)
    }
}
