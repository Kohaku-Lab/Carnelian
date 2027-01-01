//! An expression whose result on failure is given after `fallback`.

use crate::check::checker::Checker;
use crate::check::values::rescue::going_on::INSTEAD;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, ExprKind};
use crate::syntax::{tree, write_value};
use crate::types::Type;

impl Checker {
    /// Check the other arm from the states in which the protected expression could fail.
    pub(super) fn fallback(
        &mut self,
        left: &tree::Expr,
        value: Expr,
        other: Option<&tree::Expr>,
        wanted: Option<&Type>,
        used: bool,
    ) -> (ExprKind, Type) {
        let caught = self.tries.pop().expect("fallback opened a try");
        if !used || caught.came.is_empty() {
            if value.ty != Type::Broken {
                self.no_fallback(left, &value.ty, other);
            }
            return self.broken();
        }

        let success = self.state.clone();
        self.meet(caught.exits.into_iter().map(Some));
        let (yes, no, ty) = match other {
            Some(no) => {
                let (yes, no) = self.alternatives(value, no, wanted, None);
                let ty = yes.ty.clone();
                (yes, no, ty)
            }
            None => {
                let pass = Expr { kind: ExprKind::Unit, ty: Type::None, span: left.span };
                (Box::new(value), Box::new(pass), Type::None)
            }
        };
        self.meet([Some(success), Some(self.state.clone())]);

        let kind = ExprKind::Fallback {
            number: caught.number,
            yes,
            no,
            errors: caught.came,
            concrete: caught.concrete,
        };
        (kind, ty)
    }

    /// `call() or default` still needs to say what happens on failure.
    pub fn suggest_fallback(&mut self, start: usize, left: &tree::Expr, right: &tree::Expr) {
        let [wrong] = &mut self.found[start..] else { return };
        if wrong.kind != Kind::Error || wrong.span != left.span || wrong.repairs.is_empty() {
            return;
        }

        let left = write_value(left);
        let right = write_value(right);
        wrong.repairs.retain(|one| one.means != INSTEAD);
        *wrong = wrong
            .clone()
            .or("use a default on failure", format!("{left} fallback {right}"))
            .or("pass on failures, then test the value", format!("({left} or raise) or {right}"));
    }

    /// An optional value needs a presence test, not an error handler.
    fn no_fallback(&mut self, left: &tree::Expr, ty: &Type, other: Option<&tree::Expr>) {
        let message = "nothing here can fail; remove `fallback`";
        let mut wrong = Diagnostic::new(Kind::Error, left.span, message);
        if let (Type::Maybe(_), Some(other)) = (ty, other) {
            let name = match &left.kind {
                tree::ExprKind::Name(name) => name.as_str(),
                _ => {
                    wrong = wrong.or("keep the result", format!("x = {}", write_value(left)));
                    "x"
                }
            };

            let text = format!("{name} if {name} is not None else {}", write_value(other));
            wrong = wrong.or("test for None", text);
        }
        self.found.push(wrong);
    }
}
