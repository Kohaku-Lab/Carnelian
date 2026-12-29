//! Numbers and names.

use crate::check::checker::Checker;
use crate::check::values::value::known;
use crate::diagnostics::Kind;
use crate::program::ExprKind;
use crate::source::Span;
use crate::types::Type;

/// The number that digits write, which may have a `-` before them, and `0x`, `0o` or `0b`.
pub fn number_of(digits: &str) -> Option<i64> {
    let (sign, rest) = digits.strip_prefix('-').map_or(("", digits), |rest| ("-", rest));
    let base = match rest.get(..2) {
        Some("0x" | "0X") => 16,
        Some("0o" | "0O") => 8,
        Some("0b" | "0B") => 2,
        _ => return digits.parse().ok(),
    };
    i64::from_str_radix(&format!("{sign}{}", &rest[2..]), base).ok()
}

impl Checker {
    /// The number these digits write, which may have a `-` before them.
    pub fn int(&mut self, digits: &str, span: Span) -> (ExprKind, Type) {
        if let Some(number) = number_of(digits) {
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
        if name == "cls" && self.cls_owner.is_some() {
            let message = "`cls` is not a value here; call it or read a constant from it";
            let wrong = crate::diagnostics::Diagnostic::new(Kind::Type, span, message)
                .or("make an object", "cls(...)")
                .or("read a class constant or method", "cls.NAME");
            self.found.push(wrong);
            return self.broken();
        }

        if let Some(mut place) = self.place_of(name, false) {
            if self.is_known_place(&place) {
                place.span = span;
                place = known(place);
            }

            if place.root().is_some_and(|root| self.held.contains(&root)) {
                let message =
                    format!("the loop goes on in `{name}`, which nobody else can use now");
                let write = "kept = [one for one in ...]".to_owned();
                self.wrong_type(span, message, "keep what it gives before", write);
            }
            return (place.kind, place.ty);
        }

        let one = self.consts.get(&self.full(name));
        if let Some(one) = one.filter(|_| !self.names.contains_key(name)) {
            return (ExprKind::Const(one.name.clone()), one.value.ty.clone());
        }

        let full = self.full(name);
        let function = self.heads.get(&full).filter(|head| !head.is_class).cloned();
        if let (Some(head), false) = (function, self.names.contains_key(name)) {
            return self.as_value(&full, &head, span);
        }

        self.no_value(name, span);
        self.broken()
    }

    /// Says why a name has no value here. Each reason has a repair of its own.
    fn no_value(&mut self, name: &str, span: Span) {
        let full = self.full(name);
        let is_a_name = self.names.contains_key(name);

        if self.past.contains(name) && !is_a_name {
            let message = format!("`{name}` is only there in its `except`, as in Python");
            let write = format!("said = str({name})");
            return self.wrong_type(span, message, "keep what you need of it", write);
        }
        if self.closed.contains(name) && !is_a_name {
            let message = format!("`{name}` was closed at the end of its `with`");
            let write = format!("with ... as {name}:");
            return self.wrong_type(span, message, "use it in the lines below", write);
        }

        if is_a_name || self.gone.contains(name) {
            let message = format!("`{name}` has a value only on some of the ways that lead here");
            let write = format!("{name} = ...");
            return self.wrong_type(span, message, "give it one before", write);
        }

        // It is something else than a value.
        if self.enums.contains_key(&full) {
            let message = format!("`{name}` is an enum, and here a value is needed");
            return self.wrong_type(span, message, "name one of it", format!("{name}.Name"));
        }
        if self.heads.contains_key(&full) {
            let message = format!("`{name}` is a class, and here a value is needed");
            return self.wrong_type(span, message, "call it", format!("{name}(...)"));
        }
        if self.refused_method_const_name(name, span) {
            return;
        }

        let known = self.names.keys().chain(self.consts.keys()).chain(self.near.keys());
        let known: Vec<String> = known.cloned().collect();
        let message = format!("there is no `{name}` here");
        self.unknown(span, message, name, known.iter().map(String::as_str));
    }
}
