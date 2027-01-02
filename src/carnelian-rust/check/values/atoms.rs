//! Numbers and names.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::types::Type;

/// The number that digits write, which may have a `-` before them, and `0x`, `0o` or `0b`.
pub fn number_of(digits: &str) -> Option<i64> {
    let (digits, radix) = parts(digits);
    i64::from_str_radix(&digits, radix).ok()
}

/// The digits and base of an integer literal in a bigint position.
pub(super) fn parts(digits: &str) -> (std::borrow::Cow<'_, str>, u32) {
    let (sign, rest) = digits.strip_prefix('-').map_or(("", digits), |rest| ("-", rest));
    let radix = match rest.get(..2) {
        Some("0x" | "0X") => 16,
        Some("0o" | "0O") => 8,
        Some("0b" | "0B") => 2,
        _ => return (digits.into(), 10),
    };

    (format!("{sign}{}", &rest[2..]).into(), radix)
}

impl Checker {
    /// The number these digits write, which may have a `-` before them.
    pub fn int(&mut self, digits: &str, span: Span, wanted: Option<&Type>) -> (ExprKind, Type) {
        let (word, base) = parts(digits);
        if let Ok(number) = i64::from_str_radix(&word, base) {
            return (ExprKind::Int(number), Type::Int);
        }

        if wanted == Some(&Type::BigInt)
            || self.numbers.integer() == Type::BigInt && wanted.is_none()
        {
            return (ExprKind::BigInt(word.into_owned(), base), Type::BigInt);
        }
        let (least, most) = (i64::MIN, i64::MAX);
        let message = format!("this does not fit into int, which goes from {least} to {most}");
        self.wrong_type(span, message, "use an integer of any size", format!("bigint({digits})"));
        self.broken()
    }

    /// What stands for a value that is wrong.
    pub fn broken(&self) -> (ExprKind, Type) {
        (ExprKind::Broken, Type::Broken)
    }

    /// A value that is wrong, with its place.
    pub fn broken_at(&self, span: Span) -> Expr {
        Expr { kind: ExprKind::Broken, ty: Type::Broken, span }
    }

    /// `None` with its optional type where one is known.
    pub fn nothing(&self, wanted: Option<&Type>) -> (ExprKind, Type) {
        let ty = wanted.filter(|ty| matches!(ty, Type::Maybe(_)));
        (ExprKind::Nothing, ty.cloned().unwrap_or(Type::None))
    }

    /// The number with a point or an exponent that these digits write.
    pub fn float(&mut self, digits: &str, span: Span, wanted: Option<&Type>) -> (ExprKind, Type) {
        let single = matches!(wanted, Some(Type::Sized(crate::types::Size::F32)))
            || wanted.is_none() && self.numbers.float == Some(crate::types::Floats::F32);
        let parsed = digits.parse::<f64>();
        if single {
            if let (Ok(n), Ok(direct)) = (&parsed, digits.parse::<f32>()) {
                if direct != *n as f32 && direct.is_finite() {
                    return (ExprKind::Float(f64::from(direct)), Type::Float);
                }
            }
        }

        match parsed {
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
            place.span = span;
            if !self.local_read(&place, name) {
                return self.broken();
            }
            let place = self.narrowed(place);

            if let Some(item) = place.root().and_then(|root| self.borrowed_entry(root, self.line)) {
                self.wrong(Kind::Type, span, format!("`{item}` still uses an entry of `{name}`"));
                return self.broken();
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
            return (ExprKind::Const(one.reference()), one.value.ty.clone());
        }

        let full = self.full(name);
        let function = self.heads.get(&full).filter(|head| !head.is_class).cloned();
        if let (Some(head), false) = (function, self.names.contains_key(name)) {
            return self.as_value(&full, &head, span);
        }

        if let Some(value) = self.unit_value(name, span) {
            return value;
        }
        if !self.missing_import(name) {
            self.no_value(name, span);
        }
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
