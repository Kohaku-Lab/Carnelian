//! Entries of a dict that get a value made of the one before, which looks for the key once.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, StmtKind, Why};
use crate::lower::plan::place as in_memory;
use crate::lower::statements::assign::computes;
use crate::lower::values::{Lowered, Rep};
use crate::program::{self, ExprKind, VarId};
use crate::types::builtins::Method;

impl Lowerer<'_> {
    /// `all[key] = value`, or the same for something in the entry, where `value` looks at that place once.
    pub fn renewed(
        &mut self,
        place: &program::Expr,
        value: &program::Expr,
    ) -> Option<Vec<StmtKind>> {
        let before = self.looks_at(place, value)?;

        // `all.get(key, first)`: there may be no value yet.
        if let (ExprKind::Entry { of, key }, ExprKind::Method { args, .. }) =
            (&place.kind, &before.kind)
        {
            if !key.ty.is_plain() {
                self.note_because(key, Why::NewKey);
            }
            let old = self.plan.free("old");
            let first = self.plain(&args[1]);
            let was = Expr::name(&old).method("copied", vec![]).method("unwrap_or", vec![first]);

            let value = Box::new(self.with(before, was, value));
            let args =
                vec![self.lend(of), self.key(key), Expr::Closure { params: vec![old], value }];
            return Some(vec![StmtKind::Value(self.help(Helper::Renew, args))]);
        }

        let found = self.place(place);
        let found = match found.rep {
            Rep::MutRef => found.expr,
            _ => Expr::BorrowMut(Box::new(found.expr)),
        };
        let name = self.plan.free("place");
        let one = Expr::name(&name).deref();

        let computes = computes(value);
        let value = self.with(before, one.clone(), value);
        let begin = StmtKind::Let { mutable: false, name, ty: None, value: Some(found) };
        let line = match computes {
            true => StmtKind::compute(one, value),
            false => StmtKind::Assign { place: one, value },
        };
        Some(vec![begin, line])
    }

    /// A small value, in which `made` stands for the value `one` in it.
    fn with(&mut self, one: &program::Expr, made: Expr, value: &program::Expr) -> Expr {
        let made = (in_memory(one), Lowered::new(made, Rep::Plain));
        let around = self.instead.replace(made);
        let value = self.plain(value);
        self.instead = around;
        value
    }

    /// Where `value` looks at the entry `place`, if that is all it has to do with that dict.
    fn looks_at<'a>(
        &self,
        place: &program::Expr,
        value: &'a program::Expr,
    ) -> Option<&'a program::Expr> {
        let root = place.root()?;
        let is_small = place.ty.is_plain() && value.ty.is_plain();
        if !is_small || !is_in_entry(place) || !place.is_fixed() || value.does_something() {
            return None;
        }

        let (mut found, mut count) = (None, 0);
        value.walk(&mut |one| {
            count += usize::from(is_var(one, root));
            if self.is_before(place, one) {
                found = Some(one);
            }
        });
        found.filter(|_| count == 1)
    }

    /// Whether a value is what stands in a place now.
    fn is_before(&self, place: &program::Expr, value: &program::Expr) -> bool {
        match (&place.kind, &value.kind) {
            (ExprKind::Entry { of, key }, ExprKind::Method { method, of: other, args, .. })
                if *method == Method::Get && args.len() == 2 =>
            {
                let is_same = self.written(of) == self.written(other);
                is_same && self.written(key) == self.written(&args[0])
            }
            _ => value.is_place() && self.written(place) == self.written(value),
        }
    }
}

/// Whether a value is this variable.
fn is_var(value: &program::Expr, var: VarId) -> bool {
    matches!(value.kind, ExprKind::Local(one) if one == var)
}

/// Whether a place is an entry of a dict, or something in one.
fn is_in_entry(place: &program::Expr) -> bool {
    matches!(place.kind, ExprKind::Entry { .. }) || place.part_of().is_some_and(is_in_entry)
}
