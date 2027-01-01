//! A value as one of another type, and questions about which type one has.

use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper};
use crate::layout;
use crate::steps::Slot;
use crate::types::{ClassName, Size, Type};

impl Plain<'_> {
    /// Stores an already evaluated float, checking values not known at compile time.
    pub(in crate::form::plain) fn small_float(&mut self, value: Expr) -> Expr {
        if matches!(value, Expr::Float(n) if Size::F32.holds_float(n)) {
            return value.cast("f32");
        }
        let line = self.places.line(self.span);
        self.help(Helper::FitFloat, vec![value, line])
    }

    /// A conversion to the type named at the destination.
    pub(super) fn converted_slot(&mut self, value: Expr, source: &Type, target: &Type) -> Expr {
        let line = self.places.line(self.span);
        if let Some(one) = self.error_conversion(value.clone(), source, target) {
            return one;
        }
        match (source, target) {
            (Type::BigInt, Type::Int) => Expr::call("carnelian_std::bigint::bound", value.borrow()),
            (Type::BigInt, Type::Float) => {
                let float = Expr::call("carnelian_std::bigint::float", value.borrow());
                self.help(Helper::BigResult, vec![float, line])
            }
            (Type::Sized(Size::U64 | Size::Usize), Type::Int) => {
                self.help(Helper::Count, vec![value, line])
            }
            (Type::Int, Type::Sized(Size::I64)) | (Type::Sized(Size::I64), Type::Int) => value,
            (Type::Float, Type::Sized(Size::F64)) | (Type::Sized(Size::F64), Type::Float) => value,
            (_, Type::Float | Type::Sized(Size::F64)) => value.cast("f64"),
            (_, Type::Int) => value.cast("i64"),
            (Type::Float, Type::Sized(Size::F32)) => self.small_float(value),
            (_, Type::Sized(Size::F32)) => value.cast("f32"),

            (_, Type::Sized(_)) => {
                self.needs(Helper::Fit);
                Expr::HelpAs {
                    helper: Helper::Fit,
                    ty: layout::stored(target),
                    args: vec![value, line],
                }
            }
            (_, Type::Distinct(name, _)) => Expr::call(&layout::type_name(name), value),
            (Type::Class(of, _), Type::Class(above, _)) if above.is_error => {
                self.as_above(&of.path, &above.path, value)
            }
            (Type::Class(of, _), Type::Class(kind, _)) => self.as_kind(value, of, kind, target),
            (_, Type::Any(..)) => {
                let pointer = match source {
                    Type::Any(..) => value,
                    Type::Int | Type::Float | Type::Sized(_) => {
                        let function = format!("std::rc::Rc::<{}>::new", layout::stored(source));
                        Expr::call(&function, value)
                    }
                    _ => Expr::call("std::rc::Rc::new", value),
                };
                Expr::As { value: Box::new(pointer), ty: layout::stored(target) }
            }
            _ => self.no_rust("this conversion"),
        }
    }

    /// A variant question tests just the tag, without moving any of the contents.
    pub(super) fn is_variant(&mut self, slot: Slot, variant: &str) -> Expr {
        let ty = &self.body.slots[slot].ty;
        let Type::Enum(one) = ty.bare() else { return self.no_rust("this variant test") };
        let path = layout::type_name(&one.name);
        let name = layout::variant_name(variant);
        let mut pattern = if one.members.is_empty() {
            format!("{path}::{name} {{ .. }}")
        } else {
            format!("{path}::{name}(..)")
        };

        if matches!(ty, Type::Maybe(_)) {
            pattern = format!("Some({pattern})");
        }
        Expr::Matches { value: Box::new(self.looked_at(slot)), pattern }
    }

    /// A type question asks the trait object for the identity of the concrete type.
    pub(super) fn instance(&mut self, slot: Slot, target: &Type) -> Expr {
        let ty = layout::stored(target);
        let of = &self.body.slots[slot].ty;
        if self.settled.contains(&slot) {
            return Expr::Bool(false);
        }
        if matches!(of.bare(), Type::Class(name, _) if name.is_error) {
            let value = self.looked_at(slot);
            if !matches!(of, Type::Maybe(_)) {
                return self.tests_failure(value, of, target);
            }
            let test = self.tests_failure(Expr::name("one"), of.bare(), target);
            let asks = Expr::Closure { params: vec!["one".into()], value: Box::new(test) };
            return value.method("as_ref", vec![]).method("is_some_and", vec![asks]);
        }
        if matches!(of.bare(), Type::Class(..)) {
            let is_maybe = matches!(of, Type::Maybe(_));
            let is = |one: Expr| Expr::call(&format!("crn::kin::is::<{ty}>"), one);
            if !is_maybe {
                return is(self.lent(slot));
            }
            let test = Expr::Closure {
                params: vec!["one".into()],
                value: Box::new(is(Expr::name("one"))),
            };
            return self.name(slot).method("as_ref", vec![]).method("is_some_and", vec![test]);
        }
        let of = self.looked_at(slot);
        let id = Expr::Call { function: format!("std::any::TypeId::of::<{ty}>"), args: vec![] };
        if let Type::Any(name) = &self.body.slots[slot].ty {
            let owner = layout::type_name(name);
            return Expr::Call { function: format!("{owner}::__crn_is"), args: vec![of, id] };
        }
        of.method("__crn_is", vec![id])
    }

    /// Another handle to the same object. One of a class below has to be there, or this stops.
    fn as_kind(&mut self, value: Expr, of: &ClassName, kind: &ClassName, target: &Type) -> Expr {
        let ty = layout::stored(target);
        if self.program.is_below(&of.path, &kind.path) {
            return Expr::call(&format!("{ty}::from"), value);
        }

        // From a class that is at neither end the way leads by the one at the top.
        let value = match self.program.top_of(&of.path) {
            Some(top) if !self.program.is_below(&kind.path, &of.path) => {
                Expr::call(&format!("{}::from", layout::handle_name(top)), value)
            }
            _ => value,
        };

        let line = self.places.line(self.span);
        let found = Expr::call(&format!("crn::kin::of::<{ty}>"), value);
        self.help(Helper::Surely, vec![found, Expr::Text(kind.to_string()), line])
    }
}
