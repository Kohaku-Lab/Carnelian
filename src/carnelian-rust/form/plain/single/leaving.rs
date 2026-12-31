//! Things that leave their only pointer, to stand right in something else.

use crate::form::plain::variables::How;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, StmtKind};
use crate::homes::{Held, Home};
use crate::layout;
use crate::steps::{Link, Slot};
use crate::types::Type;

impl Plain<'_> {
    /// A displaced iterator can run its own cleanup. Install the replacement first.
    pub(super) fn rebind(&mut self, root: Slot, value: Expr) -> StmtKind {
        let ty = &self.body.slots[root].ty;
        let fallible = matches!(ty, Type::Iterator(one) if !one.raises.is_empty());
        if !fallible || !self.begins.begins_with(root, How::First) {
            return self.refill(root, value);
        }

        // Reinitializing a moved name does not displace anything.
        let moved = self
            .homes
            .held
            .iter()
            .flatten()
            .any(|&(slot, how)| slot == root && matches!(how, Held::Move | Held::TakeOut));
        if moved {
            return self.refill(root, value);
        }

        let args = vec![Expr::BorrowMut(Box::new(self.name(root))), value];
        let old = Expr::Call { function: "std::mem::replace".to_owned(), args };
        StmtKind::Value(self.discard(old))
    }

    /// A replaced dictionary entry is optional even when the value type isn't.
    pub(super) fn release_old(&self, ty: Option<&Type>, link: &Link, old: Expr) -> Expr {
        if matches!(ty, Some(Type::Iterator(one)) if !one.raises.is_empty()) {
            if matches!(link, Link::Key(_)) {
                let body = self.discard(Expr::name("item"));
                let close = Expr::Closure { params: vec!["item".into()], value: Box::new(body) };
                return old.method("into_iter", vec![]).method("for_each", vec![close]);
            }
            return self.discard(old);
        }
        Expr::call("drop", old)
    }

    /// A passive release reports an error at the line that replaced the handle.
    pub(super) fn discard(&self, old: Expr) -> Expr {
        let at = self.places.said(self.span).trim_end_matches(": ").to_owned();
        old.method("discard", vec![Expr::Text(at)])
    }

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
