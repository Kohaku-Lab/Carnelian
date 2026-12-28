//! Variables and places that get a value.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, StmtKind};
use crate::lower::types::owned;
use crate::lower::values::Rep;
use crate::program::{self, ExprKind, VarId};
use crate::source::Span;
use crate::types::Type;

impl Lowerer<'_> {
    /// A variable that gets its value later.
    pub fn declare(&mut self, var: VarId) -> Vec<StmtKind> {
        let (mutable, name) = (self.plan.changes(var), self.plan.rust(var));
        vec![StmtKind::Let { mutable, name, ty: None, value: None }]
    }

    /// `var = value`.
    pub fn set(&mut self, var: VarId, value: &program::Expr, is_first: bool) -> Vec<StmtKind> {
        let name = self.plan.rust(var);

        // A new list is built under its own name.
        if let ExprKind::Comprehension(made) = &value.kind {
            if is_first && !self.plan.says(value, &name) {
                return self.build(made, &name, self.plan.is_view(var));
            }
        }
        if !is_first {
            if let Some(lines) = self.longer(var, value) {
                return lines;
            }
        }

        // Rust learns nothing from a `None` alone.
        let is_none = matches!(value.kind, ExprKind::Nothing);
        let ty = is_none.then(|| owned(&value.ty));
        let value = self.owned(value);
        let mutable = self.plan.changes(var);
        vec![match is_first {
            true => StmtKind::Let { mutable, name, ty, value: Some(value) },
            false => StmtKind::Assign { place: Expr::Name(name), value },
        }]
    }

    /// `var = var + text`, as an addition to the text that is there.
    fn longer(&mut self, var: VarId, value: &program::Expr) -> Option<Vec<StmtKind>> {
        let parts = parts(value);
        let [first, others @ ..] = parts.as_slice() else {
            return None;
        };

        let is_itself = matches!(first.kind, ExprKind::Local(one) if one == var);
        let is_simple = others.iter().all(|part| {
            !part.does_something() && !part.vars().contains(&var) && part.ty == Type::Str
        });
        if others.is_empty() || !is_itself || !is_simple {
            return None;
        }

        let name = self.plan.rust(var);
        let push = |part| Expr::name(&name).method("push_str", vec![part]);
        Some(others.iter().map(|part| StmtKind::Value(push(self.read(part)))).collect())
    }

    /// `place = value`.
    pub fn put(&mut self, place: &program::Expr, value: &program::Expr) -> Vec<StmtKind> {
        if let ExprKind::Entry { of, key } = &place.kind {
            let given = vec![self.owned(key), self.owned(value)];
            let (lines, given) = self.before(of, &[key, value], given, of.is_steady());

            let insert = self.place(of).expr.method("insert", given);
            let lines = lines.into_iter().map(|line| line.kind);
            return lines.chain([StmtKind::Value(insert)]).collect();
        }

        let value = self.owned(value);
        let target = self.place(place);
        let place = match target.rep {
            Rep::MutRef => target.expr.deref(),
            _ => target.expr,
        };
        vec![StmtKind::Assign { place, value }]
    }

    /// `del place`, where the place is an entry of a dict.
    pub fn delete(&mut self, place: &program::Expr) -> Vec<StmtKind> {
        let ExprKind::Entry { of, key } = &place.kind else {
            unreachable!("only an entry of a dict is deleted");
        };

        let removed = self.removed(of, key, place.span);
        vec![StmtKind::Value(removed)]
    }

    /// The value of an entry that is taken out of a dict.
    pub fn removed(&mut self, of: &program::Expr, key: &program::Expr, span: Span) -> Expr {
        let key = self.key(key);
        let of = self.lend(of);
        let line = self.line(span);
        self.help(Helper::Remove, vec![of, key, line])
    }
}

/// The parts of a text that is joined from several, from the first to the last.
pub fn parts(value: &program::Expr) -> Vec<&program::Expr> {
    match &value.kind {
        ExprKind::Join { left, right } if value.ty == Type::Str => {
            [parts(left), parts(right)].concat()
        }
        _ => vec![value],
    }
}
