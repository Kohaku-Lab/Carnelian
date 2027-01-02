//! `and`, `or`, `not`, comparisons and choices.

mod comparing;
mod identity;
mod widths;
mod words;

use crate::check::checker::Checker;
use crate::program::Expr;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// Two alternative results with a common type. A condition narrows the second arm.
    pub fn alternatives(
        &mut self,
        yes: Expr,
        no: &tree::Expr,
        wanted: Option<&Type>,
        asked: Option<&tree::Expr>,
    ) -> (Box<Expr>, Box<Expr>) {
        let ty = match wanted {
            Some(ty) => ty.clone(),
            None if matches!(no.kind, tree::ExprKind::None) => yes.ty.clone().or_none(),
            None => self.with_other(yes.ty.clone(), no, asked.map(|one| (one, false))),
        };
        let yes = self.fit(yes, &ty);

        let ty = &yes.ty;
        let take = |checker: &mut Self| {
            checker.expected(no, ty, |given| {
                format!("this is one of both, and they are {ty} and {given}")
            })
        };
        let no = match asked {
            Some(asked) => self.supposing(asked, false, take),
            None => take(self),
        };
        (Box::new(yes), Box::new(no))
    }
}
