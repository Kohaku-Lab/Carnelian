//! What a call may keep, as far as the types tell.

use crate::check::checker::Checker;
use crate::check::sharing::{Hold, Owner};
use crate::program::Expr;
use crate::types::Type;

impl Checker {
    /// Who holds what a call gives. Only the head of the function is looked at.
    pub fn owner_of_a_call(&self, function: &str, args: &[Expr], gives: &Type) -> Owner {
        let given: Vec<Type> = args.iter().flat_map(|arg| self.reach(&arg.ty)).collect();
        let with = format!("perhaps in what `{function}` was given");
        let mut owner = Owner::alone();

        if given.contains(gives) {
            owner.outer = Hold::is_also(&with);
        }
        if self.inside(gives).iter().any(|part| given.contains(part)) {
            owner.inner = Hold::holds_also(&with);
        }

        owner
    }

    /// Notes that what a call was given may be in what it gives.
    pub fn keep_args(&mut self, function: &str, args: &[Expr], gives: &Type) {
        let reached = self.reach(gives);
        let with = format!("perhaps in what `{function}` gave");

        for arg in args {
            if reached.contains(&arg.ty) {
                self.keep(arg, &with);
            }
            if self.inside(&arg.ty).iter().any(|part| reached.contains(part)) {
                self.keep_inside(arg, &with);
            }
        }
    }

    /// The types of everything that can change in a value of this type, and its own.
    fn reach(&self, ty: &Type) -> Vec<Type> {
        let mut reached = self.inside(ty);
        if ty.can_change() && !reached.contains(ty) {
            reached.push(ty.clone());
        }
        reached
    }

    /// The types of everything that can change inside a value of this type.
    fn inside(&self, ty: &Type) -> Vec<Type> {
        let mut reached = Vec::new();
        let mut open = self.parts(ty);

        while let Some(ty) = open.pop() {
            if ty.can_change() && !reached.contains(&ty) {
                open.extend(self.parts(&ty));
                reached.push(ty);
            }
        }

        reached
    }

    /// The types right inside a value of this type.
    fn parts(&self, ty: &Type) -> Vec<Type> {
        match ty {
            Type::List(item) => vec![(**item).clone()],
            Type::Class(name) => {
                let fields = self.heads.get(name).map_or(&[][..], |head| &head.params);
                fields.iter().map(|field| field.ty.clone()).collect()
            }
            _ => vec![],
        }
    }
}
