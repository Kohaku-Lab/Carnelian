//! Values that get a second place.

use crate::check::checker::Checker;
use crate::check::sharing::{Hold, Owner};
use crate::program::{Expr, ExprKind, Role, VarId};
use crate::source::Span;
use crate::types::Type;

impl Checker {
    /// Who holds a value that a new variable gets.
    pub fn owner(&self, value: &Expr) -> Owner {
        if !value.ty.can_change() {
            return Owner::alone();
        }

        match &value.kind {
            ExprKind::Local(_) => Owner::also(&self.root_name(value)),
            ExprKind::Field { .. } | ExprKind::Index { .. } => {
                Owner::also(&format!("in {}", self.root_name(value)))
            }
            ExprKind::Hold { body, .. } => self.owner(body),
            ExprKind::Call { function, args } => self.owner_of_a_call(function, args, &value.ty),

            // Something new, which may hold what is elsewhere.
            _ => Owner { outer: Hold::Own, inner: self.inner(value) },
        }
    }

    /// Who holds what is in a value that was just made.
    fn inner(&self, value: &Expr) -> Hold {
        let children: Vec<&Expr> = match &value.kind {
            ExprKind::List(items) | ExprKind::Make { args: items, .. } => items.iter().collect(),
            ExprKind::Comprehension(one) => vec![&one.element],

            ExprKind::Slice { of, .. } => {
                return match &value.ty {
                    Type::List(item) if item.can_change() => {
                        Hold::holds_also(&format!("in {}", self.root_name(of)))
                    }
                    _ => Hold::Own,
                }
            }
            _ => return Hold::Own,
        };

        let mut hold = Hold::Own;
        for child in children {
            match self.owner(child) {
                Owner { outer: Hold::Own, inner } => hold.add(inner),
                _ => hold.add(Hold::holds_also(&self.root_name(child))),
            }
        }
        hold
    }

    /// Notes that a value is in the place `with` from now on, if it is somewhere else already.
    pub fn keep(&mut self, value: &Expr, with: &str) {
        if !value.ty.can_change() {
            return;
        }

        match &value.kind {
            ExprKind::Local(var) => {
                self.hold(*var, Owner { outer: Hold::is_also(with), inner: Hold::Own });
            }
            ExprKind::Field { .. } | ExprKind::Index { .. } => self.keep_inside(value, with),

            ExprKind::Slice { of, .. } => {
                if matches!(&value.ty, Type::List(item) if item.can_change()) {
                    self.keep_inside(of, with);
                }
            }
            ExprKind::Comprehension(one) => self.keep(&one.element, with),
            _ => {}
        }
    }

    /// Notes that something in a value is in the place `with` from now on.
    pub fn keep_inside(&mut self, value: &Expr, with: &str) {
        if let Some(root) = value.root() {
            self.hold(root, Owner { outer: Hold::Own, inner: Hold::holds_also(with) });
        }
    }

    /// Adds to who holds a variable. What holds an item holds something in the list.
    fn hold(&mut self, var: VarId, owner: Owner) {
        if let Role::Item(Some(list)) = self.vars[var].role {
            let inner = match (&owner.outer, &owner.inner) {
                (Hold::Shared(how), _) => {
                    Hold::Shared(how.replacen("is", "holds something that is", 1))
                }
                (_, inner) => inner.clone(),
            };
            self.hold(list, Owner { outer: Hold::Own, inner });
        }

        self.owners[var].outer.add(owner.outer);
        self.owners[var].inner.add(owner.inner);
    }

    /// Says so when changing `place` would change something else too. `written` is how the
    /// program says that place.
    pub fn may_change(&mut self, place: &Expr, written: &str, span: Span) {
        let Some(root) = place.root() else {
            return;
        };

        let owner = &self.owners[root];
        let is_part = !matches!(place.kind, ExprKind::Local(_));
        let hold = match (&owner.outer, &owner.inner) {
            (Hold::Own, Hold::Own) => return,
            (Hold::Own, _) if !is_part => return,
            (Hold::Own, inner) => inner,
            (outer, _) => outer,
        };

        let name = self.root_name(place);
        let message = match hold {
            Hold::Shared(how) => format!("{name} {how}, and both would change"),
            _ => format!("{name} belongs to the caller, and would change there too"),
        };
        let own = format!("own = [one for one in {written}]");
        self.wrong_type(span, message, "change a list of your own", own);
    }

    /// The name of the variable a value belongs to, as messages say it.
    pub fn root_name(&self, value: &Expr) -> String {
        match value.root() {
            Some(root) => format!("`{}`", self.vars[root].name),
            None => "another value".to_owned(),
        }
    }
}
