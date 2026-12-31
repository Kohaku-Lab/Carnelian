//! Things that leave their only pointer, to stand right in something else.

use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper};
use crate::homes::Home;
use crate::layout;
use crate::types::Type;

impl Plain<'_> {
    /// Data transferred out of its only pointer.
    pub(super) fn taken(&mut self, ty: &Type, name: Expr) -> Expr {
        let of_class = |pointer: &dyn Fn(&str) -> String| {
            let from = format!("{}::from", pointer(&layout::rust(ty, Home::Own)));
            Expr::call(&from.replacen('<', "::<", 1), name.clone())
        };

        if ty.has_own_parts() {
            return self.given_at(name);
        }
        if self.has_own_fields(ty) {
            return self.given_at(of_class(&layout::whole));
        }

        let pointer = match ty {
            Type::Class(class, _) if !crate::types::is_of_project(class) => {
                of_class(&layout::shared)
            }
            _ => name,
        };
        let line = self.places.line(self.span);
        self.help(Helper::TakeShared, vec![pointer, line])
    }

    /// The thing of a pointer that knows of the names for its parts.
    fn given_at(&self, pointer: Expr) -> Expr {
        let at = self.places.said(self.span).trim_end_matches(": ").to_owned();
        let function = "carnelian_std::own::Given::given".to_owned();
        Expr::Call { function, args: vec![pointer, Expr::Text(at)] }
    }

    /// Whether something stands right in the objects of a class.
    fn has_own_fields(&self, ty: &Type) -> bool {
        let Type::Class(name, _) = ty else { return false };
        let mut all = self.program.classes.iter().chain(&self.program.others);
        all.find(|one| one.name.path == name.path)
            .is_some_and(|one| one.fields.iter().any(|field| matches!(field.ty, Type::Own(_))))
    }
}
