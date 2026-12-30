//! Any value.

use crate::check::checker::Checker;
use crate::check::flow::canonical_place;
use crate::check::near::bare_builtin;
use crate::check::values::calls::{widened, written_in};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, ExprKind};
use crate::syntax::tree;
use crate::types::builtins::Function;
use crate::types::{short, Size, Type};

impl Checker {
    /// A value with its type.
    pub fn value(&mut self, value: &tree::Expr) -> Expr {
        self.value_as(value, None)
    }

    /// A value that has to be of type `wanted`. `differs` says what is wrong when it is another.
    pub fn expected(
        &mut self,
        value: &tree::Expr,
        wanted: &Type,
        differs: impl FnOnce(&Type) -> String,
    ) -> Expr {
        let value = self.value_as(value, Some(wanted));
        self.infer_collection(&value, wanted.bare(), value.span);
        let value = self.as_function(fitted(self.as_any(value, wanted), wanted), wanted);

        if !wanted.takes(&value.ty) {
            let before = self.found.len();
            match wanted.takes(value.ty.bare()) {
                true => self.may_be_none(&value, &format!("and here {wanted} is needed")),
                false => self.differs(&value, wanted, differs),
            }
            self.collection_origin(&value, before, value.span.start);
        }
        value
    }

    /// Says that a value is not of type `wanted`.
    pub fn differs(&mut self, value: &Expr, wanted: &Type, differs: impl FnOnce(&Type) -> String) {
        // What a `lambda` gives was said there.
        let is_said = self
            .found
            .last()
            .is_some_and(|one| value.span.start < one.span.start && one.span.end <= value.span.end);
        if is_said && matches!(value.ty, Type::Function(_)) {
            return;
        }

        match (wanted.bare(), &value.ty) {
            (_, Type::Function(_)) if !matches!(wanted, Type::Function(_)) => self.is_called(value),
            (Type::Class(name, _), Type::Class(given, _)) if self.is_kind_of(given, name) => {
                let write = format!("any {}", short(name));
                let means = "let the place take every kind of it";
                self.wrong_type(value.span, differs(&value.ty), means, write);
            }
            (Type::Any(name, false), Type::Class(..) | Type::Enum(_)) => {
                let write = format!("implement {} for {}:", short(name), value.ty);
                self.wrong_type(value.span, differs(&value.ty), "give it the trait", write);
            }

            (Type::Distinct(..), _) => {
                let write = format!("{}(...)", wanted.bare());
                self.wrong_type(value.span, differs(&value.ty), "make it one", write);
            }
            (_, Type::Distinct(_, base)) => {
                let write = format!("{}(...)", base.widened());
                self.wrong_type(value.span, differs(&value.ty), "take its value", write);
            }

            (Type::Int, Type::BigInt) => {
                self.wrong_type(
                    value.span,
                    differs(&value.ty),
                    "convert explicitly",
                    "int(...)".to_owned(),
                );
            }

            (Type::Sized(size), _) if value.ty.is_number() => {
                if !self.has_room(value, *size) {
                    return;
                }
                let write = format!("{}(...)", size.name());
                self.wrong_type(value.span, differs(&value.ty), "make it one", write);
            }
            _ => self.wrong(Kind::Type, value.span, differs(&value.ty)),
        }
    }

    /// Says that a function stands where what it gives is needed.
    fn is_called(&mut self, value: &Expr) {
        let name = match &value.kind {
            ExprKind::Closure(one) => match one.value.as_ref().map(|one| &one.kind) {
                Some(ExprKind::Call { function, .. }) => short(function).to_owned(),
                _ => "f".to_owned(),
            },
            ExprKind::Local(var) => self.vars[*var].name.clone(),
            _ => "f".to_owned(),
        };
        let message = format!("`{name}` is a function, and here a value is needed");
        self.wrong_type(value.span, message, "call it", format!("{name}(...)"));
    }

    /// Says that a value may be `None`, which does not fit for the reason `why`.
    pub fn may_be_none(&mut self, value: &Expr, why: &str) {
        let mut wrong = Diagnostic::new(Kind::Type, value.span, format!("this may be None, {why}"));
        if let Some(place) = canonical_place(value) {
            let mut written = self.vars[place.var].name.clone();
            for field in &place.fields {
                written.push('.');
                written.push_str(field);
            }
            wrong = wrong.or("ask for it", format!("if {written} is not None:"));
            self.found.push(wrong);
            return;
        }

        let name = match &value.kind {
            ExprKind::Local(var) => self.vars[*var].name.clone(),
            ExprKind::Field { name, .. } => name.clone(),
            _ => "one".to_owned(),
        };
        wrong = wrong.or("give it a name before", format!("{name} = ..."));
        wrong = wrong.or("ask for it", format!("if {name} is not None:"));
        self.found.push(wrong);
    }

    /// `of is None`, or `of is not None`.
    fn is_none(&mut self, of: &tree::Expr, is_not: bool) -> (ExprKind, Type) {
        // It may be asked again where it is known.
        let of = match self.value(of) {
            Expr { kind: ExprKind::Known(inner), .. } => *inner,
            of => of,
        };

        match &of.ty {
            Type::Maybe(_) => (ExprKind::IsNone { of: Box::new(of), is_not }, Type::Bool),
            Type::Broken => self.broken(),
            ty => {
                self.wrong(Kind::Type, of.span, format!("this is {ty}, and never None"));
                self.broken()
            }
        }
    }

    /// A value with its type, where `wanted` tells an empty list what it holds.
    pub fn value_as(&mut self, value: &tree::Expr, wanted: Option<&Type>) -> Expr {
        let (written, span) = (value, value.span);
        let is_source = std::mem::take(&mut self.is_source);
        let inside = wanted.map(Type::bare);

        let (kind, ty) = match &value.kind {
            tree::ExprKind::Int(digits) => self.int(digits, span, inside),
            tree::ExprKind::Float(digits) => self.float(digits, span),
            tree::ExprKind::Text(text) => (ExprKind::Text(text.clone()), Type::Str),
            tree::ExprKind::Bytes(bytes) => (ExprKind::Bytes(bytes.clone()), Type::Bytes),
            tree::ExprKind::Bool(one) => (ExprKind::Bool(*one), Type::Bool),
            tree::ExprKind::Name(name) => self.name(name, span),
            tree::ExprKind::None => self.nothing(wanted),
            tree::ExprKind::IsNone { of, is_not } => self.is_none(of, *is_not),

            tree::ExprKind::Negate(inner) => self.negated(inner, span, inside),
            tree::ExprKind::Binary { op, left, right } => {
                self.binary(*op, left, right, span, inside)
            }
            tree::ExprKind::Logic { op, left, right } => self.logic(*op, left, right, wanted),
            tree::ExprKind::Compare { first, rest } => self.compared(first, rest, span),
            tree::ExprKind::Choice { condition, yes, no } => {
                self.choice(condition, yes, no, wanted)
            }
            tree::ExprKind::Rescue { value, how } => {
                self.rescued(value, how, wanted, (span, is_source))
            }

            tree::ExprKind::Await(inner) => self.wait_for(inner, inside, span),
            tree::ExprKind::Call { .. } => self.call(value, inside),
            tree::ExprKind::Attribute { of, name } => self.attribute(of, name, value),

            tree::ExprKind::Index { of, at } => self.index(of, at),
            tree::ExprKind::Slice { of, from, to, step } => self.slice(of, from, to, step),
            tree::ExprKind::Lambda(one) => self.lambda(one, inside, span),
            _ => self.made_of_others(value, inside),
        };

        // A number that has only so much room is an int or a float, unless the program says it is not.
        let made = self.in_its_place(Expr { kind, ty, span }, written, is_source);
        if !matches!(made.ty, Type::Function(_)) {
            self.can_leave(&made.ty, span);
        }
        match inside == Some(&made.ty) || makes_a_size(written) {
            true => made,
            false => widened(made),
        }
    }

    /// A value that is made of others, where `inside` is the type that is wanted.
    fn made_of_others(&mut self, value: &tree::Expr, inside: Option<&Type>) -> (ExprKind, Type) {
        let span = value.span;

        match &value.kind {
            tree::ExprKind::Not(_) => {
                let not = self.condition(value);
                (not.kind, not.ty)
            }

            tree::ExprKind::Bind { name, value } => {
                let message = "`:=` must be the first value tested by `if` or `elif`".to_owned();
                let line = format!("{} = {}", name.text, crate::syntax::write_value(value));
                self.wrong_type(span, message, "give it a line of its own", line);
                self.broken()
            }

            tree::ExprKind::Unpacked { value, .. } => {
                let message = "this call cannot unpack arguments here".to_owned();
                self.wrong_type(span, message, "give one value", crate::syntax::write_value(value));
                self.broken()
            }

            tree::ExprKind::List(items) => self.list(items, inside, span),
            tree::ExprKind::Expanded { dict, parts } => self.expanded(*dict, parts, inside, span),
            tree::ExprKind::Tuple(parts) => self.tuple(parts, inside, span),
            tree::ExprKind::Set(items) => self.set(items, inside, span),
            tree::ExprKind::SetComprehension(one) => self.set_comprehension(one, inside, span),

            tree::ExprKind::Dict(entries) => self.dict(entries, inside, span),
            tree::ExprKind::Comprehension(one) | tree::ExprKind::Generator(one) => {
                self.comprehension(one, inside, span)
            }
            tree::ExprKind::DictComprehension(one) => self.dict_comprehension(one, inside, span),
            tree::ExprKind::Format(parts) => self.formatted(parts),
            _ => unreachable!("only values that are made of others come here"),
        }
    }
}

/// Whether a value is `u8(...)`, or the same for another size.
fn makes_a_size(value: &tree::Expr) -> bool {
    match &value.kind {
        tree::ExprKind::Call { callee, .. } => matches!(
            &callee.kind,
            tree::ExprKind::Name(name) if Size::named(bare_builtin(name)).is_some()
        ),
        _ => false,
    }
}

/// The value as `wanted`, where an int stands for a float, and any value for one that may be `None`.
pub fn fitted(value: Expr, wanted: &Type) -> Expr {
    if let Some(union) = wanted.union() {
        if union.members.contains(&value.ty) {
            let (span, name) = (value.span, value.ty.tag());
            let kind = ExprKind::Variant { of: union.name.clone(), name, args: vec![value] };
            return Expr { kind, ty: wanted.clone(), span };
        }
        return value;
    }

    if let Type::Maybe(inner) = wanted {
        if matches!(value.kind, ExprKind::Nothing) {
            return Expr { ty: wanted.clone(), ..value };
        }

        let value = match value.ty {
            Type::Maybe(_) | Type::None | Type::Broken => return value,
            _ => fitted(value, inner),
        };
        if !inner.takes(&value.ty) {
            return value;
        }

        let span = value.span;
        return Expr { kind: ExprKind::Some(Box::new(value)), ty: wanted.clone(), span };
    }

    if let Type::Sized(size) = wanted {
        return written_in(value, *size);
    }
    if *wanted == Type::BigInt && value.ty == Type::Int {
        let span = value.span;
        let kind = ExprKind::Builtin { function: Function::BigInt, args: vec![value] };
        return Expr { kind, ty: Type::BigInt, span };
    }
    if *wanted != Type::Float || !matches!(value.ty, Type::Int | Type::BigInt) {
        return value;
    }

    let span = value.span;
    Expr { kind: ExprKind::ToFloat(Box::new(value)), ty: Type::Float, span }
}

/// The value where it is not `None`.
pub fn known(value: Expr) -> Expr {
    let Type::Maybe(inner) = &value.ty else { return value };

    let (ty, span) = ((**inner).clone(), value.span);
    Expr { kind: ExprKind::Known(Box::new(value)), ty, span }
}
