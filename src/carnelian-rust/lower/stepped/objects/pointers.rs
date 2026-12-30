//! Variables that are pointers: to look into what they point to, or to have it, too.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::Expr;
use crate::lower::names::handle_name;
use crate::program::{self, by_steps, ExprKind, VarId};
use crate::types::Type;

/// Whether a value of this type is a pointer that Rust does not hide behind a name.
pub fn is_shared(ty: &Type) -> bool {
    match ty {
        Type::Rust(one) => !one.borrows,
        Type::List(_) | Type::Set(_) | Type::Dict(..) => true,
        _ => false,
    }
}

/// A new object behind a pointer.
pub fn shared(value: Expr) -> Expr {
    Expr::call("std::rc::Rc::new", Expr::call("std::cell::RefCell::new", value))
}

/// The same for a value of the type `ty`, which may have things right inside of it.
pub fn shared_as(ty: &Type) -> Box<dyn FnOnce(Expr) -> Expr> {
    match ty {
        Type::Class(name, _) => {
            let from = format!("{}::from", handle_name(name));
            Box::new(move |value| Expr::call(&from, value))
        }

        ty if ty.has_own_parts() => {
            Box::new(|value| Expr::call("carnelian_std::own::Root::new", value))
        }
        _ => Box::new(shared),
    }
}

/// Whether a value of this type is behind a pointer that `own` takes away.
pub fn is_pointed(ty: &Type) -> bool {
    is_shared(ty) || matches!(ty, Type::Class(name, _) if !name.is_error)
}

impl Lowerer<'_> {
    /// Whether an object has the thing of this field itself.
    pub fn is_own_field(&self, ty: &Type, field: &str) -> bool {
        let Some(class) = ty.key() else { return false };
        let names = self.field_names.get(class).into_iter().flatten();
        let types = self.fields.get(class).into_iter().flatten();
        names.zip(types).any(|(name, ty)| name == field && matches!(ty, Type::Own(_)))
    }

    /// Whether an object of this type has something itself.
    pub fn has_own_fields(&self, ty: &Type) -> bool {
        let fields = ty.key().and_then(|class| self.fields.get(class)).into_iter().flatten();
        matches!(ty, Type::Class(..)) && fields.into_iter().any(|ty| matches!(ty, Type::Own(_)))
    }

    /// Whether objects of this type stay behind a name that everybody who has one shares. Only what is in
    /// them has to be borrowed.
    pub fn is_handle(&self, ty: &Type) -> bool {
        by_steps()
            && matches!(ty, Type::Class(name, _) if !name.is_error && !crate::types::is_of_project(name))
    }

    /// A variable, or what it refers to where that is small.
    pub fn variable(&self, var: VarId) -> Expr {
        let name = Expr::Name(self.plan.rust(var));
        if self.plan.shared.contains(&var) {
            return match self.plan.changing.contains(&var) {
                true if self.types[var].has_own_parts() => self.asked(name).deref(),
                true => name.method("borrow_mut", vec![]).deref(),
                false => name.method("borrow", vec![]).deref(),
            };
        }

        match self.derefs.contains(&var) {
            true => name.deref(),
            false => name,
        }
    }

    /// The pointer that a variable is, to look at. What is written as text is known by it.
    pub fn pointed(&self, value: &program::Expr) -> Option<Expr> {
        match value.kind {
            ExprKind::Local(var) if self.plan.shared.contains(&var) => {
                Some(Expr::Name(self.plan.rust(var)).borrow())
            }
            _ => None,
        }
    }

    /// What a pointer to something with things right inside of it points to, to change that. First it is asked
    /// whether a name still stands for something that would move.
    pub fn asked(&self, of: Expr) -> Expr {
        let Some(question) = &self.plan.asks else {
            return of.method("borrow_mut", vec![]);
        };
        let mut args = vec![of.borrow()];
        args.extend(question.about.iter().cloned());
        args.push(Expr::Text(question.line.clone()));
        Expr::Call { function: format!("carnelian_std::own::moving::{}", question.what), args }
    }

    /// Whether a value is the name of something with things right inside of it, or of such a thing.
    pub fn is_direct(&self, value: &program::Expr) -> bool {
        match value.kind {
            ExprKind::Local(var) => value.ty.has_own_parts() || self.plan.parts.contains(&var),
            _ => false,
        }
    }

    /// Another pointer to the object of a variable, if the variable is one.
    pub fn pointer(&self, value: &program::Expr) -> Option<Expr> {
        match value.kind {
            // A thing itself goes on to the one place that it is for.
            ExprKind::Local(var) if self.plan.own.contains(&var) => {
                Some(Expr::Name(self.plan.rust(var)))
            }

            ExprKind::Local(var) if self.plan.shared.contains(&var) => {
                Some(Expr::Name(self.plan.rust(var)).method("clone", vec![]))
            }
            _ => None,
        }
    }
}
