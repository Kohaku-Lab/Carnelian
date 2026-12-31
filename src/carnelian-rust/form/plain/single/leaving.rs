//! Things that leave their only pointer, to stand right in something else.

use crate::form::plain::variables::How;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, StmtKind};
use crate::homes::{Held, Home};
use crate::layout;
use crate::steps::{Link, Slot};
use crate::types::{is_of_project, Type};

impl Plain<'_> {
    /// Closes it again. The end of a block does that by itself.
    pub fn closes(&mut self, slot: Slot, is_end: bool) -> Option<StmtKind> {
        let at = self.open.iter().rposition(|(one, _)| *one == slot)?;
        let (_, name) = self.open.remove(at);
        (!is_end).then(|| StmtKind::Value(Expr::call("drop", Expr::Name(name))))
    }

    /// Gives a name something new, and lets go of what it had after that.
    pub(super) fn rebind(&mut self, root: Slot, value: Expr) -> StmtKind {
        let ty = &self.body.slots[root].ty;
        let fallible = ty.is_fallible_iterator();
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

    /// Lets go of what stood at a place before.
    pub(super) fn release_old(&self, ty: Option<&Type>, link: &Link, old: Expr) -> Expr {
        if ty.is_some_and(Type::is_fallible_iterator) {
            if matches!(link, Link::Key(_)) {
                let body = self.discard(Expr::name("item"));
                let close = Expr::Closure { params: vec!["item".into()], value: Box::new(body) };
                return old.method("into_iter", vec![]).method("for_each", vec![close]);
            }
            return self.discard(old);
        }
        Expr::call("drop", old)
    }

    /// Lets go of an iterator, whose last error is reported with this line.
    pub(super) fn discard(&self, old: Expr) -> Expr {
        let at = self.places.site(self.span);
        old.method("discard", vec![Expr::Text(at)])
    }

    /// Data transferred out of its only pointer.
    pub(super) fn taken(&mut self, ty: &Type, name: Expr) -> Expr {
        let name = match ty.bare() {
            Type::Class(of, _) if self.program.has_kinds(ty) => {
                let line = self.places.line(self.span);
                let class = Expr::Text(ty.bare().to_string());
                let exact = format!("crn::kin::exact::<{}>", layout::exact_name(of));
                let exact = Expr::call(&exact, name);
                self.help(Helper::Exactly, vec![exact, class, line])
            }
            _ => name,
        };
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
            Type::Class(class, _) if !is_of_project(class) => of_class(&layout::shared),
            _ => name,
        };
        let line = self.places.line(self.span);
        self.help(Helper::TakeShared, vec![pointer, line])
    }

    /// The thing of a pointer that knows of the names for its parts.
    fn given_at(&self, pointer: Expr) -> Expr {
        let at = self.places.site(self.span);
        let function = "carnelian_std::own::Given::given".to_owned();
        Expr::Call { function, args: vec![pointer, Expr::Text(at)] }
    }

    /// Whether something stands right in the objects of a class.
    fn has_own_fields(&self, ty: &Type) -> bool {
        let Type::Class(name, _) = ty else { return false };
        let mut all = self.program.classes.iter().chain(&self.program.others);
        all.find(|one| one.name.path == name.path).is_some_and(|one| self.program.is_rooted(one))
    }
}
