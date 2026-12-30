//! Variables that are pointers: to look into what they point to, or to have it, too.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::Expr;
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

impl Lowerer<'_> {
    /// Whether objects of this type stay behind a name that everybody who has one shares. Only what is in
    /// them has to be borrowed.
    pub fn is_handle(&self, ty: &Type) -> bool {
        by_steps() && matches!(ty, Type::Class(name, _) if !self.errors.contains(name))
    }

    /// A variable, or what it refers to where that is small.
    pub fn variable(&self, var: VarId) -> Expr {
        let name = Expr::Name(self.plan.rust(var));
        if self.plan.shared.contains(&var) {
            let looks = if self.plan.changing.contains(&var) { "borrow_mut" } else { "borrow" };
            return name.method(looks, vec![]).deref();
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

    /// Another pointer to the object of a variable, if the variable is one.
    pub fn pointer(&self, value: &program::Expr) -> Option<Expr> {
        match value.kind {
            ExprKind::Local(var) if self.plan.shared.contains(&var) => {
                Some(Expr::Name(self.plan.rust(var)).method("clone", vec![]))
            }
            _ => None,
        }
    }
}
