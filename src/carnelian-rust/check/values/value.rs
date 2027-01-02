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
            return match &value.kind {
                ExprKind::AsAny(of) if self.is_below(&of.ty, inner) => self.no_place(of, inner),
                _ => owning(value),
            };
        }

        let value = self.value_as(value, Some(wanted));
        self.check_argument(value, wanted, view, differs)
    }

    /// A list read once by a built-in operation, not a parameter holding a list.
    pub fn expected_items(
        &mut self,
        value: &tree::Expr,
        wanted: &Type,
        differs: impl FnOnce(&Type) -> String,
    ) -> Expr {
        let value = self.read_items(value, Some(wanted));
        self.check_argument(value, wanted, false, differs)
    }

    /// Fit the checked value, retaining the distinction between lends and ordinary arguments.
    fn check_argument(
        &mut self,
        value: Expr,
        wanted: &Type,
        view: bool,
        differs: impl FnOnce(&Type) -> String,
    ) -> Expr {
        if view && value.ty.has_own_parts() && &value.ty.with_pointers() == wanted {
            return value;
        }
        if self.own_source.python && *wanted == Type::Int && value.ty == Type::BigInt {
            let int = crate::types::builtins::Function::Int;
            return super::operators::converted(value, int, Type::Int);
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

    /// Says that a list or a dict has its things itself, where one with pointers to them is needed.
    pub(super) fn has_its_things(&mut self, value: &Expr, wanted: &Type, message: String) {
        let wrong = Diagnostic::new(Kind::Type, value.span, message)
            .or("say so where it goes", value.ty.to_string())
            .or("let it have pointers", wanted.to_string());
        self.found.push(wrong);
    }

    /// Says that a function stands where what it gives is needed.
    pub(super) fn is_called(&mut self, value: &Expr) {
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

        if matches!(value.kind, ExprKind::Handled { .. }) {
            if let Some(text) = self.own_source.text.get(value.span.start..value.span.end) {
                let write = format!("found = {text}\nassert found is not None");
                wrong = wrong.or("handle None separately", write);
            }
        }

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
            tree::ExprKind::Float(digits) => self.float(digits, span, inside),
            tree::ExprKind::Text(text) => (ExprKind::Text(text.clone()), Type::Str),
            tree::ExprKind::Bytes(bytes) => (ExprKind::Bytes(bytes.clone()), Type::Bytes),
            tree::ExprKind::Bool(one) => (ExprKind::Bool(*one), Type::Bool),
            tree::ExprKind::Name(name) => inside
                .and_then(|wanted| self.callable_as_closure(value, wanted))
                .unwrap_or_else(|| self.name(name, span)),
            tree::ExprKind::None => self.nothing(wanted),

            tree::ExprKind::Unary(op, inner) => self.unary(*op, inner, span, inside),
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
            tree::ExprKind::Call { .. } => {
                let made = self.call(value, inside);
                if self.is_no_value(value, &made.0) {
                    self.broken()
                } else {
                    made
                }
            }
            tree::ExprKind::Attribute { of, name } => inside
                .and_then(|wanted| self.callable_as_closure(value, wanted))
                .unwrap_or_else(|| self.attribute(of, name, value)),

            tree::ExprKind::Index { of, at } => self.index(of, at),
            _ => self.made_of_others(value, inside),
        };

        self.checked_value(written, (kind, ty), inside, is_source)
    }

    /// A checked expression in its context, including the use of a call as a source.
    pub(in crate::check) fn checked_value(
        &mut self,
        written: &tree::Expr,
        (kind, ty): (ExprKind, Type),
        inside: Option<&Type>,
        is_source: bool,
    ) -> Expr {
        let span = written.span;
        // A number that has only so much room is an int or a float, unless the program says it is not.
        let ty = ty.held().clone();
        let made = self.in_its_place(Expr { kind, ty, span }, written, is_source);
        self.notes_absent(&made.ty);
        if !matches!(made.ty, Type::Function(_)) {
            self.can_leave(&made.ty, span);
        }

        let made = self.numeric_result(made, inside);
        if let Some(Type::Sized(size)) = inside {
            if made.ty.is_number() {
                return crate::check::values::operators::write_number(made, *size);
            }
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
                let message =
                    "`:=` must be the first value tested by `if`, `elif` or `while`".to_owned();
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
