//! Any value.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Sign};
use crate::lower::names::name;
use crate::lower::plan::place;
use crate::lower::values::{Hold, Lowered, Rep};
use crate::program::{self, ExprKind};
use crate::types::Type;

impl Lowerer<'_> {
    /// A value, held in the way that costs nothing.
    pub fn value(&mut self, value: &program::Expr) -> Lowered {
        if let Some((_, made)) = self.instead.as_ref().filter(|(at, _)| *at == place(value)) {
            return made.clone();
        }
        self.worked_out(value)
    }

    /// The same for a value that nothing stands for yet.
    fn worked_out(&mut self, value: &program::Expr) -> Lowered {
        let (expr, rep) = match &value.kind {
            ExprKind::Int(number) => (Expr::Int(*number), Rep::Plain),
            ExprKind::BigInt(digits, base) => (Self::big_literal(digits, *base), Rep::New),
            ExprKind::Float(number) => (Expr::Float(*number), Rep::Plain),
            ExprKind::Bool(one) => (Expr::Bool(*one), Rep::Plain),
            ExprKind::Text(text) => (Expr::Text(text.clone()), Rep::Slice),
            ExprKind::Bytes(bytes) => (Expr::Bytes(bytes.clone()), Rep::Slice),
            ExprKind::Const(name) => self.named_value(name, &value.ty),
            ExprKind::ClassConst { of, name, lazy } => {
                self.class_const_value(of, name, &value.ty, *lazy)
            }

            ExprKind::Nothing => (Expr::name("None"), Rep::New),
            ExprKind::Some(inner) => (Expr::call("Some", self.owned(inner)), Rep::New),
            ExprKind::Known(inner) => self.known(inner, &value.ty),
            ExprKind::Local(var) => (self.variable(*var), self.reps[*var]),
            ExprKind::Hold { var, value, body } => (self.hold(*var, value, body), Rep::New),

            ExprKind::ToFloat(inner) => (self.float_of(inner), Rep::Plain),
            ExprKind::Distinct(inner) => self.distinct(inner, &value.ty),
            ExprKind::Widened(inner) => (self.widened(inner, value.span), Rep::Plain),
            ExprKind::Narrowed(inner) => (self.narrowed(inner, &value.ty, value.span), Rep::Plain),
            ExprKind::Negate(_) | ExprKind::Arithmetic { .. } => self.combined(value),

            ExprKind::Field { .. }
            | ExprKind::Part { .. }
            | ExprKind::Index { .. }
            | ExprKind::Entry { .. } => self.part_of(value),

            ExprKind::Call { .. }
            | ExprKind::CallStatic(_)
            | ExprKind::CallMethod { .. }
            | ExprKind::Fields { .. }
            | ExprKind::Unit
            | ExprKind::Open { .. }
            | ExprKind::AsAny(_)
            | ExprKind::Closure(_)
            | ExprKind::CallValue { .. } => self.called(value),

            ExprKind::Rust(_)
            | ExprKind::Make { .. }
            | ExprKind::Lend(_)
            | ExprKind::Give(_)
            | ExprKind::Builtin { .. }
            | ExprKind::Method { .. } => self.called(value),

            _ => self.decision(value),
        };

        Lowered::new(expr, if value.ty.is_plain() { Rep::Plain } else { rep })
    }

    /// Arithmetic, negation, or set/dict union operators.
    fn combined(&mut self, value: &program::Expr) -> (Expr, Rep) {
        if let ExprKind::Arithmetic { op, left, right } = &value.kind {
            let (a, b) = match (&left.ty, &right.ty) {
                (Type::BigInt, _) => {
                    return (self.big_operation(*op, left, right, value.span), Rep::New)
                }
                (Type::Rust(_), _) | (_, Type::Rust(_)) => (self.owned(left), self.owned(right)),
                (Type::Set(_) | Type::Dict(..), _) => (self.read(left), self.read(right)),
                _ => return (self.arithmetic(value), Rep::Plain),
            };
            return (Expr::binary(a, Sign::Op(*op), b), Rep::New);
        }

        if let ExprKind::Negate(inner) = &value.kind {
            let arg = match inner.ty {
                Type::BigInt => self.read(inner),
                Type::Rust(_) => self.owned(inner),
                _ => return (self.arithmetic(value), Rep::Plain),
            };
            return (Expr::Negate(Box::new(arg)), Rep::New);
        }
        (self.arithmetic(value), Rep::Plain)
    }

    /// What is in another value.
    fn part_of(&mut self, value: &program::Expr) -> (Expr, Rep) {
        match &value.kind {
            ExprKind::Field { of, name: field } if matches!(of.ty.bare(), Type::Any(..)) => {
                let rep = if program::by_steps() { Rep::New } else { Rep::lent(&value.ty) };
                (self.plain(of).method(&name(field), vec![]), rep)
            }
            ExprKind::Field { of, name: field } => {
                let name = self.field_of(of, field);
                let looks = self.is_handle(&of.ty);
                let of = self.plain(of);
                let of = if looks { of.method("borrow", vec![]) } else { of };
                (Expr::Field { of: Box::new(of), name }, Rep::Place)
            }

            ExprKind::Part { of, at } => {
                let of = Box::new(self.plain(of));
                (Expr::Field { of, name: at.to_string() }, Rep::Place)
            }

            ExprKind::Index { of, at } if of.ty == Type::Str => {
                self.note_scan(value);
                let args = vec![self.read(of), self.plain(at), self.line(value.span)];
                (self.help(Helper::CharAt, args), Rep::Slice)
            }
            ExprKind::Index { of, at } if of.ty == Type::Bytes => {
                let args = vec![self.read(of), self.plain(at), self.line(value.span)];
                let one = self.help(Helper::Item, args).deref();
                (Expr::call("i64::from", one), Rep::Plain)
            }

            ExprKind::Index { of, at } => self.index(of, at, value),
            ExprKind::Entry { of, key } => {
                let args = vec![self.read(of), self.key(key), self.line(value.span)];
                let entry = self.help(Helper::Entry, args);
                (if value.ty.is_plain() { entry.deref() } else { entry }, Rep::Ref)
            }
            _ => unreachable!("only parts of other values come here"),
        }
    }

    /// Something that is called.
    fn called(&mut self, value: &program::Expr) -> (Expr, Rep) {
        match &value.kind {
            ExprKind::Call { .. } | ExprKind::CallStatic(_) | ExprKind::CallMethod { .. } => {
                let made = self.call_itself(value);
                match value.lends() {
                    Some((lent, _)) => self.for_caller(made, lent, value),
                    None => (made, Rep::New),
                }
            }

            ExprKind::Rust(call) => self.rust_call(call, value.span),
            ExprKind::Make { class, left_out, args } => {
                (self.make(class, &value.ty, left_out, args), Rep::New)
            }
            ExprKind::Fields { class, args } => (self.of_fields(class, args), Rep::New),
            ExprKind::Unit => (Expr::Unit, Rep::Plain),
            ExprKind::Open { value, optional } => (self.opened(value, *optional), Rep::Ref),
            ExprKind::AsAny(inner) => (self.as_any(inner, &value.ty), Rep::New),
            ExprKind::Closure(one) => (self.closure(one, false), Rep::New),
            ExprKind::CallValue { of, args } => (self.call_value(of, args), Rep::New),
            ExprKind::Lend(place) => (self.lend(place), Rep::MutRef),
            ExprKind::Give(inner) => (self.contents(inner), Rep::New),

            ExprKind::Builtin { function, args } => self.builtin(*function, args, value.span),
            ExprKind::Method { method, of, args } => {
                self.method(value, *method, of, args, value.span)
            }
            _ => unreachable!("only calls come here"),
        }
    }

    /// A list, a dict or a text that is made.
    fn collection(&mut self, value: &program::Expr) -> (Expr, Rep) {
        match &value.kind {
            ExprKind::List(items) => (self.items(items, &value.ty), Rep::New),
            ExprKind::Dict(entries) => (self.entries(entries, &value.ty), Rep::New),
            ExprKind::Spread(parts) => (self.spread(parts, &value.ty, value.span), Rep::New),
            ExprKind::Options { parts, reserved } => {
                (self.options(parts, reserved, value.span), Rep::New)
            }

            ExprKind::Set(items) => (self.members(items, &value.ty), Rep::New),
            ExprKind::Tuple(parts) => {
                let items = parts.iter().map(|part| match part.kind {
                    ExprKind::Nothing if part.ty == Type::None => Expr::Unit,
                    ExprKind::Nothing => self.typed_none(&part.ty),
                    _ => self.owned(part),
                });
                (Expr::Tuple(items.collect()), Rep::New)
            }

            ExprKind::Variant { of, name, args } => (self.variant(of, name, args), Rep::New),
            ExprKind::SetComprehension(made) => (self.set_of(made), Rep::New),
            ExprKind::Slice { of, from, to, step } => {
                self.slice(of, from.as_deref(), to.as_deref(), step.as_deref(), value.span)
            }
            ExprKind::Join { .. } => (self.joined(value), Rep::New),
            ExprKind::Repeat { of, times } => (self.repeated(of, times), Rep::New),
            ExprKind::Format(pieces) => (self.formatted(pieces), Rep::New),

            ExprKind::Comprehension(made) => (self.block_of(made, Hold::Own), Rep::New),
            ExprKind::DictComprehension(made) => (self.dict_of(made), Rep::New),
            ExprKind::Test(test) => (self.test(test), Rep::Plain),
            ExprKind::Sort(sort) => (self.sort(sort, value.span), Rep::Plain),
            ExprKind::Sorted(sort) => (self.sorted(sort, value.span), Rep::New),
            _ => unreachable!("a program with a mistake is not lowered"),
        }
    }

    /// A value that depends on what is true, or on what can be had.
    fn decision(&mut self, value: &program::Expr) -> (Expr, Rep) {
        match &value.kind {
            ExprKind::Contains { of, item } => (self.contains(of, item), Rep::Plain),
            ExprKind::Truth(inner) => (self.truth(inner), Rep::Plain),
            ExprKind::IsVariant { of, variant } => (self.is_variant(of, variant), Rep::Plain),
            ExprKind::IsInstance { of, target } => (self.is_instance(of, target), Rep::Plain),

            ExprKind::IsNone { of, is_not } => {
                let method = if *is_not { "is_some" } else { "is_none" };
                (self.plain(of).method(method, vec![]), Rep::Plain)
            }
            ExprKind::Not(inner) => (self.plain(inner).turned(), Rep::Plain),
            ExprKind::Logic { op, left, right } => {
                let (left, right) = (self.plain(left), self.plain(right));
                (Expr::binary(left, Sign::Logic(*op), right), Rep::Plain)
            }

            ExprKind::Compare { op, left, right } => (self.compared(*op, left, right), Rep::Plain),
            ExprKind::Choice { condition, yes, no } => {
                self.choose(condition, yes, no, &value.ty, false)
            }

            ExprKind::Handled { call, raises, how, exit } => {
                let made = self.handled(call, raises, (how, *exit), value.span);
                match (&call.kind, call.lends()) {
                    (_, Some((lent, _))) => self.for_caller(made, lent, call),
                    (ExprKind::Rust(one), _) if one.raises => {
                        self.given(made, &one.gives, value.span)
                    }
                    _ => (made, Rep::New),
                }
            }

            ExprKind::Leave(how, exit) => (self.leave(how, *exit, value.span), Rep::New),
            _ => self.collection(value),
        }
    }

    /// A value that can be kept.
    pub fn owned(&mut self, value: &program::Expr) -> Expr {
        if let Some(pointer) = self.pointer(value) {
            return pointer;
        }
        if let ExprKind::Closure(one) = &value.kind {
            return self.stored(one, Some(&value.ty));
        }
        if let ExprKind::Choice { condition, yes, no } = &value.kind {
            return self.choose(condition, yes, no, &value.ty, true).0;
        }

        if let Some(got) = self.owned_get(value).or_else(|| self.owned_from_temp(value)) {
            return got;
        }
        if self.is_boxed_field(value) {
            return self.read_maybe(value, value.ty.bare()).method("cloned", vec![]);
        }

        let made = self.value(value);

        // A variable that is not needed again can be given away (unless moving out of a Drop struct).
        let can_move =
            made.rep == Rep::Place && self.plan.is_last(value) && !self.is_drop_field(value);
        match can_move {
            true => made.expr,
            false => self.kept(made, value),
        }
    }

    /// A value that is only looked at.
    pub fn read(&mut self, value: &program::Expr) -> Expr {
        if let ExprKind::Open { value, optional } = &value.kind {
            return self.opened(value, *optional);
        }
        if let (Type::Maybe(inner), false) = (&value.ty, value.ty.is_plain()) {
            return self.read_maybe(value, inner);
        }
        match value.ty {
            Type::Any(..) => self.read_any(value),
            Type::Function(_) => self.borrowed_callback(value),
            _ => self.value(value).read(),
        }
    }

    /// A value as it comes.
    pub fn plain(&mut self, value: &program::Expr) -> Expr {
        self.value(value).expr
    }
}
