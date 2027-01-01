//! What is said when a value is not of the type that its place wants.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::types::{short, Type};

impl Checker {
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

        if let Some((means, write)) = self.differs_in_kind(value, wanted.bare()) {
            return self.wrong_type(value.span, differs(&value.ty), means, write);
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

            (Type::List(_), Type::Tuple(_)) => {
                let text =
                    self.own_source.text.get(value.span.start..value.span.end).unwrap_or("t");
                let write = format!("list({text})");
                self.wrong_type(value.span, differs(&value.ty), "make a list", write);
            }
            (ty, Type::Str) if ty.template_item().is_some() => self.need_template(value, ty),
            (Type::Str, ty) if ty.template_item().is_some() => self.template_not_text(value.span),

            (Type::Any(name), _) if name == "__crn_std::sqlite::SqlValue" => {
                self.wrong(Kind::Type, value.span, "bind a scalar field, not the whole object");
            }

            (_, Type::Function(_)) if !matches!(wanted, Type::Function(_)) => self.is_called(value),
            (Type::Any(name), Type::Class(..) | Type::Enum(_)) => {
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
                let convert = format!("{}(...)", self.numbers.shown(wanted));
                self.wrong_type(value.span, message, "convert explicitly", convert);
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

    /// The repair for objects of a class that is a kind of another one, if this is about such.
    fn differs_in_kind(&self, value: &Expr, wanted: &Type) -> Option<(&'static str, String)> {
        if let Some(both) = self.class_of_both(wanted, &value.ty) {
            return Some(("give the name the type of both", both.to_string()));
        }

        // Others may put a cat into it, and then it would not be a list of dogs any more.
        let (Type::List(all) | Type::Set(all) | Type::Dict(_, all)) = wanted else { return None };
        if !self.is_below_item(&value.ty, all) {
            return None;
        }
        let name = match &value.kind {
            ExprKind::Local(var) => &self.vars[*var].name,
            _ => "all",
        };
        Some(("say what it holds where it is made", format!("{name}: {wanted} = ...")))
    }

    /// Whether what a list, a set or a dict of this type holds is of a class below another one.
    fn is_below_item(&self, given: &Type, of: &Type) -> bool {
        let item = match given.bare() {
            Type::List(item) | Type::Set(item) | Type::Dict(_, item) => item.held(),
            _ => return false,
        };
        let (Type::Class(item, _), Type::Class(of, _)) = (item, of.held()) else { return false };
        item != of && self.is_kind_of(item, of)
    }
}
