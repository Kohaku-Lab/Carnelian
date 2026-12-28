//! Numbers and names.

use crate::check::checker::Checker;
use crate::check::values::value::known;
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
        if let Some(mut place) = self.place_of(name, false) {
            if self.is_known(name) {
                place.span = span;
                place = known(place);
            }
            return (place.kind, place.ty);
        }

        if self.names.contains_key(name) || self.gone.contains(name) {
            let message = format!("`{name}` has a value only on some of the ways that lead here");
            self.wrong_type(span, message, "give it one before", format!("{name} = ..."));
        } else if let Some(head) = self.heads.get(name) {
            let what = if head.is_class { "class" } else { "function" };

            let message = format!("`{name}` is a {what}, and here a value is needed");
            self.wrong_type(span, message, "call it", format!("{name}(...)"));
        } else {
            let known: Vec<String> = self.names.keys().cloned().collect();
            let message = format!("there is no `{name}` here");
            self.unknown(span, message, name, known.iter().map(String::as_str));
        }
        self.broken()
    }
}
