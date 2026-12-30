//! Lists and texts that hold the same several times.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper};
use crate::lower::values::collections::best::better;
use crate::program::{self, ExprKind};
use crate::types::Type;

impl Lowerer<'_> {
    /// A text or a list, several times behind each other.
    pub fn repeated(&mut self, of: &program::Expr, times: &program::Expr) -> Expr {
        if let Some(made) = self.filled(of, times) {
            return made;
        }
        if of.ty != Type::Str {
            let args = vec![self.read(of), self.plain(times)];
            return self.help(Helper::Repeat, args);
        }

        let is_settled = self.plan.ints.is_settled(times);
        let times = match self.plain(times) {
            Expr::Int(number) => Expr::Int(number.max(0)),
            times => better("max", (is_settled, times), (false, Expr::Int(0))).cast("usize"),
        };
        self.plain(of).method("repeat", vec![times])
    }

    /// `[item] * 16` as a list that is made at once.
    fn filled(&mut self, of: &program::Expr, times: &program::Expr) -> Option<Expr> {
        match (&of.kind, &times.kind) {
            (ExprKind::List(items), ExprKind::Int(count @ 0..)) if items.len() == 1 => {
                Some(Expr::Filled { item: Box::new(self.owned(&items[0])), count: *count })
            }
            _ => None,
        }
    }
}
