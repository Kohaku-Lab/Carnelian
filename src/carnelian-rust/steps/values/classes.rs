//! Steps that depend on which class an object has, where that may be one below the one that is named.

use crate::program::StaticCall;
use crate::steps::values::calls::{lent, open, viewed};
use crate::steps::writer::Writer;
use crate::steps::{Does, Slot};
use crate::types::builtins::Function;
use crate::types::Type;

impl Writer {
    /// Whether an object of this type may be of a class below that of the type.
    pub fn has_kinds(&self, ty: &Type) -> bool {
        matches!(ty.bare(), Type::Class(name, _) if self.parents.contains(&name.path))
    }

    /// A call of a method that belongs to a class. It may be that of the object which is asked, and comes last.
    pub(super) fn of_static(&mut self, one: &StaticCall) -> (Does, Vec<Slot>) {
        let (class, name) = (one.class.clone(), one.name.clone());
        let (class_types, types) = (one.class_types.clone(), one.types.clone());
        let (open, changes) = (open(&one.args), lent(&one.args, 0));
        let views = viewed(&one.args, 0);
        let by = one.by.as_deref().filter(|by| self.has_kinds(&by.ty));
        let mut args = self.values(&one.args);
        args.extend(by.map(|by| self.value(by)));
        let by_object = by.is_some();

        let does =
            Does::Static { class, by_object, class_types, name, types, open, changes, views };
        (does, args)
    }

    /// What makes the copy of a value of this type. What is in it may be of a class below, and lead back.
    pub(super) fn cloner(&self, function: Function, ty: &Type) -> Function {
        match ty {
            Type::Class(..) if self.has_kinds(ty) => Function::CloneKind,
            _ if !self.parents.is_empty() && is_whole(ty) => Function::CloneRound,
            _ => function,
        }
    }
}

/// Whether a value can have objects in it, and be found again on a way through these.
fn is_whole(ty: &Type) -> bool {
    let can_be = matches!(ty, Type::Class(..) | Type::List(_) | Type::Set(_) | Type::Dict(..));
    can_be && ty.has(&|one| matches!(one, Type::Class(..)))
}
