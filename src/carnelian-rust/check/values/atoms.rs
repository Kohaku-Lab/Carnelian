//! Numbers and names.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::ExprKind;
use crate::source::Span;
use crate::types::Type;

impl Checker {
    /// The number these digits write, which may have a `-` before them.
    pub fn int(&mut self, digits: &str, span: Span) -> (ExprKind, Type) {
        if let Ok(number) = digits.parse() {
            return (ExprKind::Int(number), Type::Int);
        }

        let (least, most) = (i64::MIN, i64::MAX);
        let message = format!("this does not fit into int, which goes from {least} to {most}");
        self.wrong(Kind::Type, span, message);
        self.broken()
    }

    /// The number with a point or an exponent that these digits write.
    pub fn float(&mut self, digits: &str, span: Span) -> (ExprKind, Type) {
        match digits.parse::<f64>() {
            Ok(number) if number.is_finite() => (ExprKind::Float(number), Type::Float),
            _ => {
                self.wrong(Kind::Type, span, "this does not fit into float");
                self.broken()
            }
        }
    }

    /// The value a name stands for.
    pub fn name(&mut self, name: &str, span: Span) -> (ExprKind, Type) {
        if let Some(local) = self.locals.get(name) {
            return (ExprKind::Local(name.to_owned()), local.ty.clone());
        }

        if let Some(head) = self.heads.get(name) {
            let what = if head.is_class { "class" } else { "function" };
            let message = format!("`{name}` is a {what}, and here a value is needed");
            self.wrong_type(span, message, "call it", format!("{name}(...)"));
        } else {
            let known = self.locals.clone();
            let message = format!("there is no `{name}` here");
            self.unknown(span, message, name, known.keys().map(String::as_str));
        }
        self.broken()
    }
}
