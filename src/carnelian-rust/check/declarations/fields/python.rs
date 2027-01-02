//! What Python cannot reach of the things that stand right inside of others.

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

    /// Refuses a field that has such a thing where Python finds no way to it. Python has a copy of what an error
    /// holds.
    pub fn field_for_python(&mut self, field: &Param, is_of_error: bool, span: Span) {
        if is_of_error {
            return self.variant_for_python(field, span);
        }

        let is_reached = match field.ty.bare() {
            Type::Own(inner) => !field.boxed && has_fixed_keys(inner) && reaches(inner),
            ty => !ty.holds_own_parts(),
        };
        if is_reached {
            return;
        }

        // The object can have the list itself, too. Then Python finds everything through the object.
        let owned = Type::Own(Box::new(field.ty.clone()));
        if field.ty.has_own_parts() && has_fixed_keys(&owned) && reaches(&owned) {
            let message = unreached(&field.name);
            return self.wrong_type(span, message, "let the object own it", owned.to_string());
        }
        self.out_of_reach(&field.name, &field.ty, span);
    }

    /// Refuses the same in what a variant of an enum or an error holds. Python has a copy of that.
    pub fn variant_for_python(&mut self, field: &Param, span: Span) {
        let is_object = matches!(field.ty.bare(), Type::Own(of) if is_object(of.bare()));
        if is_object || field.ty.holds_own_parts() {
            self.out_of_reach(&field.name, &field.ty, span);
        }
    }

    /// Refuses a parameter with such things deeper in it than a list or a dict of them.
    pub fn param_for_python(&mut self, param: &Param, span: Span) {
        let ty = &param.ty;
        let is_whole = !param.passing.collects()
            && (param.mode == Mode::Take || !matches!(ty, Type::Maybe(_)))
            && has_fixed_keys(ty)
            && reaches(ty);
        let is_reached = !ty.holds_own_parts() || is_whole;
        if !is_reached {
            self.out_of_reach(&param.name, &param.ty, span);
        }
    }

    /// Refuses the same in a result.
    pub fn result_for_python(&mut self, name: &str, head: &Head, span: Span) {
        let gives = head.gives_own.as_deref().unwrap_or(&head.gives);
        if gives.holds_own_parts() && !(has_fixed_keys(gives) && reaches(gives)) {
            self.out_of_reach(name, gives, span);
        }
    }

    /// Says so, with the same type once each thing in it has a pointer.
    fn out_of_reach(&mut self, name: &str, ty: &Type, span: Span) {
        let message = unreached(name);
        let ty = ty.mapped(&mut |one| match one {
            Type::Own(inner) if is_object(inner.bare()) => *inner,
            one => one,
        });
        self.wrong_type(span, message, "have a pointer there", ty.to_string());
    }
}

/// What is wrong with something that Python cannot reach.
fn unreached(name: &str) -> String {
    format!("Python cannot reach yet what stands right inside of `{name}`")
}

/// Whether Python finds a way to everything that stands right in something that is owned.
fn reaches(ty: &Type) -> bool {
    match ty {
        Type::Own(inner) | Type::Maybe(inner) => reaches(inner),
        Type::List(item) | Type::Dict(_, item) => match &**item {
            Type::Own(inner) => reaches(inner),
            item => !item.holds_own_parts(),
        },
        ty => !ty.holds_own_parts(),
    }
}

/// Whether the keys of all dicts stay as they are, so that a value is found by its key again. An object can change.
fn has_fixed_keys(ty: &Type) -> bool {
    !ty.has(&|one| matches!(one, Type::Dict(key, _) if key.has(&is_object)))
}

/// Whether this is an object of a class.
fn is_object(ty: &Type) -> bool {
    matches!(ty, Type::Class(..))
}
