//! What Python cannot reach: a thing that stands right inside of another one has no pointer to hold.

use crate::check::checker::{Checker, Head};
use crate::program::{Mode, Param};
use crate::source::Span;
use crate::syntax::tree::Name;
use crate::types::rust::is_fixed;
use crate::types::Type;

impl Checker {
    /// Checks that an exported parameter name is not one Rust forces PyO3 to rename.
    pub fn python_param_name(&mut self, name: &Name) {
        if is_fixed(&name.text) && name.text != "_" {
            let message = format!("`{}` cannot be the name of a parameter for Python", name.text);
            self.wrong_type(name.span, message, "rename it", format!("my_{}", name.text));
        }
    }

    /// Refuses a field with a thing right in it. A list of values that never change is read as a copy anyway.
    pub fn field_for_python(&mut self, field: &Param, span: Span) {
        let is_object = matches!(field.ty.bare(), Type::Own(of) if is_object(of.bare()));
        if is_object || has_parts(&field.ty) {
            self.out_of_reach(&field.name, &field.ty, span);
        }
    }

    /// Refuses a parameter that would share such things. One that is lent or handed over has a copy.
    pub fn param_for_python(&mut self, param: &Param, span: Span) {
        let is_copy = param.is_view || param.mode == Mode::Take;
        let is_reached = match param.ty.bare() {
            Type::List(item) | Type::Dict(_, item) if is_copy => has_parts(item.held()),
            ty => has_parts(ty),
        };
        if is_reached {
            self.out_of_reach(&param.name, &param.ty, span);
        }
    }

    /// Refuses a result with such things in it. One object that is handed over gets its pointer.
    pub fn result_for_python(&mut self, name: &str, head: &Head, span: Span) {
        let gives = head.gives_own.as_deref().unwrap_or(&head.gives);
        if has_parts(gives) {
            self.out_of_reach(name, gives, span);
        }
    }

    /// Says so, with the same type once each thing in it has a pointer.
    fn out_of_reach(&mut self, name: &str, ty: &Type, span: Span) {
        let message = format!("Python cannot reach yet what stands right inside of `{name}`");
        let ty = ty.mapped(&mut |one| match one {
            Type::Own(inner) if is_object(inner.bare()) => *inner,
            one => one,
        });
        self.wrong_type(span, message, "have a pointer there", ty.to_string());
    }
}

/// Whether a type has a list or a dict with things right in it, however far inside.
fn has_parts(ty: &Type) -> bool {
    ty.has(&|one| one.has_own_parts())
}

/// Whether this is an object of a class.
fn is_object(ty: &Type) -> bool {
    matches!(ty, Type::Class(..))
}
