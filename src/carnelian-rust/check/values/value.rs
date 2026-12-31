//! Any value.

use crate::check::checker::Checker;
use crate::check::flow::canonical_place;
use crate::check::near::bare_builtin;
use crate::check::values::calls::widened;
use crate::check::values::fitting::owning;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, ExprKind};
use crate::syntax::{tree, write_value};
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
        self.expected_argument(value, wanted, false, differs)
    }

    /// A borrowed collection may keep its items directly when the function only lends them.
    pub fn expected_argument(
        &mut self,
        value: &tree::Expr,
        wanted: &Type,
        view: bool,
        differs: impl FnOnce(&Type) -> String,
    ) -> Expr {
        if let Type::Own(inner) = wanted {
            let value = self.expected(value, inner, differs);
            return owning(value);
        }

        let value = self.value_as(value, Some(wanted));
        if view && value.ty.has_own_parts() && &value.ty.with_pointers() == wanted {
            return value;
        }
        self.infer_collection(&value, wanted.bare(), value.span);
        let value = self.tuple_as(value, wanted.bare());
        let value = self.fit(value, wanted);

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
        let span = value.span;
        let is_said =
            self.found.last().is_some_and(|d| span.start < d.span.start && d.span.end <= span.end);
        if is_said && matches!(value.ty, Type::Function(_)) {
            return;
        }

        self.type_mismatch(value, wanted, differs);
    }

    /// Suggests a correction for the two incompatible types.
    fn type_mismatch(
        &mut self,
        value: &Expr,
        wanted: &Type,
        differs: impl FnOnce(&Type) -> String,
    ) {
        match (wanted.bare(), &value.ty) {
            (Type::List(_), Type::List(_)) | (Type::Dict(..), Type::Dict(..))
                if wanted
                    .has(&|ty| matches!(ty, Type::Function(sig) if !sig.raises.is_empty())) =>
            {
                let why = "a writable collection needs the same item type";
                self.wrong(Kind::Type, value.span, format!("{}; {why}", differs(&value.ty)));
            }
            (ty, Type::Str) if ty.template_item().is_some() => self.need_template(value, ty),
            (Type::Str, ty) if ty.template_item().is_some() => self.template_not_text(value.span),

            (Type::Any(name, _), _) if name == "__crn_std::sqlite::SqlValue" => {
                self.wrong(Kind::Type, value.span, "bind a scalar field, not the whole object");
            }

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

            (Type::Distinct(..), _) | (_, Type::Distinct(..)) => {
                let (means, write) = match &value.ty {
                    Type::Distinct(_, base) if !matches!(wanted.bare(), Type::Distinct(..)) => {
                        ("take its value", format!("{}(...)", base.widened()))
                    }
                    _ => ("make it one", format!("{}(...)", wanted.bare())),
                };
                self.wrong_type(value.span, differs(&value.ty), means, write);
            }

            // The things stand right in it, and the place takes pointers to them.
            (Type::List(_) | Type::Dict(..), given)
                if given.has_own_parts() && given.with_pointers() == *wanted.bare() =>
            {
                self.has_its_things(value, wanted.bare(), differs(given));
            }

            _ => self.other_number(value, wanted.bare(), differs(&value.ty)),
        }
    }

    /// Says how a number becomes one of the type that is needed, if both are numbers.
    fn other_number(&mut self, value: &Expr, wanted: &Type, message: String) {
        match (wanted, &value.ty) {
            (Type::Int, Type::BigInt) => {
                self.wrong_type(value.span, message, "convert explicitly", "int(...)".to_owned());
            }

            (Type::Sized(size), _) if value.ty.is_number() => {
                if self.has_room(value, *size) {
                    let write = format!("{}(...)", size.name());
                    self.wrong_type(value.span, message, "make it one", write);
                }
            }
            _ => self.wrong(Kind::Type, value.span, message),
        }
    }

    /// Says that a list or a dict has its things itself, where one with pointers to them is needed.
    fn has_its_things(&mut self, value: &Expr, wanted: &Type, message: String) {
        let wrong = Diagnostic::new(Kind::Type, value.span, message)
            .or("say so where it goes", value.ty.to_string())
            .or("let it have pointers", wanted.to_string());
        self.found.push(wrong);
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
            tree::ExprKind::Name(name) => inside
                .and_then(|wanted| self.callable_as_closure(value, wanted))
                .unwrap_or_else(|| self.name(name, span)),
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
            tree::ExprKind::Attribute { of, name } => inside
                .and_then(|wanted| self.callable_as_closure(value, wanted))
                .unwrap_or_else(|| self.attribute(of, name, value)),

            tree::ExprKind::Index { of, at } => self.index(of, at),
            _ => self.made_of_others(value, inside),
        };

        // A number that has only so much room is an int or a float, unless the program says it is not.
        let ty = ty.held().clone();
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
                let line = format!("{} = {}", name.text, write_value(value));
                self.wrong_type(span, message, "give it a line of its own", line);
                self.broken()
            }

            tree::ExprKind::Unpacked { value, .. } => {
                let message = "this call cannot unpack arguments here".to_owned();
                self.wrong_type(span, message, "give one value", write_value(value));
                self.broken()
            }

            tree::ExprKind::Slice { of, from, to, step } => self.slice(of, from, to, step),
            tree::ExprKind::Lambda(one) => self.lambda(one, inside, span),
            tree::ExprKind::List(items) => self.list(items, inside, span),
            tree::ExprKind::Expanded { dict, parts } => self.expanded(*dict, parts, inside, span),
            tree::ExprKind::Tuple(parts) => self.tuple(parts, inside, span),
            tree::ExprKind::Set(items) => self.set(items, inside, span),
            tree::ExprKind::SetComprehension(one) => self.set_comprehension(one, inside, span),

            tree::ExprKind::Dict(entries) => self.dict(entries, inside, span),
            tree::ExprKind::Comprehension(one) => self.comprehension(one, inside, span),

            tree::ExprKind::Generator(one) => self.generator(one, inside, span),
            tree::ExprKind::DictComprehension(one) => {
                self.dict_comprehension(&one.key, &one.value, &one.each, inside, span)
            }
            tree::ExprKind::Format(parts) => self.formatted(parts),
            tree::ExprKind::Template(parts) => self.template(parts, inside, span),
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
