//! Pieces of a text, where nobody needs texts of their own.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper};
use crate::lower::values::text;
use crate::program::{self, ExprKind};
use crate::types::builtins::Method;

impl Lowerer<'_> {
    /// The pieces of a text, for `text.split(...)`.
    pub fn pieces(&mut self, value: &program::Expr) -> Option<Expr> {
        let ExprKind::Method { method: Method::Split, of, args, .. } = &value.kind else {
            return None;
        };
        if of.ty != crate::types::Type::Str || args.len() > 1 {
            return None;
        }

        let between = match args.as_slice() {
            [] => None,
            [arg] => match &arg.kind {
                ExprKind::Some(inner) => Some(&**inner),
                _ if arg.ty == crate::types::Type::Str => Some(arg),
                _ => return None,
            },
            _ => return None,
        };

        let of = self.read(of);
        let Some(between) = between else {
            return Some(self.help(Helper::Words, vec![of]));
        };

        let between = text(self.value(between));
        let line = self.line(value.span);
        Some(self.help(Helper::Cut, vec![of, between, line]))
    }

    /// The same as something to look at, or the list with such pieces that has a name.
    pub fn lent_pieces(&mut self, list: &program::Expr) -> Option<Expr> {
        match self.holds_pieces(list) {
            true => Some(self.read(list)),
            false => self.pieces(list).map(Expr::borrow),
        }
    }

    /// Whether the items of a list with a name are pieces of a text.
    pub fn holds_pieces(&self, list: &program::Expr) -> bool {
        match &list.kind {
            ExprKind::Local(var) => self.plan.holds_pieces(*var),
            ExprKind::Slice { of, .. } => self.holds_pieces(of),
            _ => false,
        }
    }
}
