//! Updating sets and dicts in place (`|=`).

use crate::check::checker::Checker;
use crate::check::sharing::Change;
use crate::program::{Expr, ExprKind, Op, StmtKind};
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::builtins::Method;
use crate::types::Type;

impl Checker {
    /// `target |= value`, where the target is a set. It gets more where it is, and its other names
    /// see that.
    pub(super) fn set_updated(
        &mut self,
        target: Expr,
        place: &tree::Expr,
        op: Op,
        value: &tree::Expr,
    ) -> Vec<StmtKind> {
        let (ty, span, written) = (target.ty.clone(), target.span, write_value(place));
        if op != Op::Either {
            let message = format!("`{}` would change every name of this set", op.update_mark());
            let write = format!("{written} = {written} {} ...", op.mark());
            self.wrong_type(span, message, "make a new one", write);
            return vec![];
        }

        let value =
            self.expected(value, &ty, |given| format!("`{written}` is {ty}, and this is {given}"));
        self.change(&target, Change::Itself, &written, span);
        let (method, of) = (Method::Update, Box::new(target));
        let kind = ExprKind::Method { method, of, args: vec![value] };
        vec![StmtKind::Value(Expr { kind, ty: Type::None, span })]
    }

    /// `target |= value`, where the target is a dict.
    pub(super) fn dict_updated(
        &mut self,
        target: Expr,
        place: &tree::Expr,
        op: Op,
        value: &tree::Expr,
    ) -> Vec<StmtKind> {
        let (ty, span, written) = (target.ty.clone(), target.span, write_value(place));
        if op != Op::Either {
            let message = format!("`{}` does not work on {ty}", op.update_mark());
            self.wrong_type(span, message, "what a dict can do", format!("{written} |= ..."));
            return vec![];
        }

        let value =
            self.expected(value, &ty, |given| format!("`{written}` is {ty}, and this is {given}"));
        self.change(&target, Change::Itself, &written, span);
        self.store_items(&target, &value);
        if matches!(&ty, Type::Dict(key, _) if key.can_change()) {
            self.store_keys(&target, &value);
        }

        let (method, of) = (Method::Update, Box::new(target));
        let kind = ExprKind::Method { method, of, args: vec![value] };
        vec![StmtKind::Value(Expr { kind, ty: Type::None, span })]
    }
}
