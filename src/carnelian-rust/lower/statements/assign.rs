//! Variables and places that get a value.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, StmtKind};
use crate::lower::named::needs_size;
use crate::lower::types::owned;
use crate::lower::values::{Hold, Rep};
use crate::program::{self, ExprKind, Slot, VarId};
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
        if self.plan.is_part(var) {
            return vec![self.means(var, value, is_first)];
        }

        if matches!(value.kind, ExprKind::Closure(_)) && !self.owns_callback(var) {
            let value = Some(self.plain(value));
            return vec![StmtKind::Let { mutable: false, name, ty: None, value }];
        }

        // A new list is built under its own name.
        if let ExprKind::Comprehension(made) = &value.kind {
            if is_first && !self.plan.says(value, &name) {
                let hold = match self.plan.is_view(var) {
                    true if self.lends == Some(true) => Hold::Lent,
                    true => Hold::Seen,
                    false => Hold::Own,
                };
                return self.build(made, &name, hold);
            }
        }

        if !is_first {
            if let Some(lines) = self.longer(var, value) {
                return lines;
            }
        }

        if is_first {
            if let Some(line) = self.lent_line(var, value) {
                return vec![line];
            }
        }

        // Rust learns nothing from a `None` alone.
        let ty = (matches!(value.kind, ExprKind::Nothing) || needs_size(value))
            .then(|| owned(&value.ty));
        let (computes, value, mutable) =
            (computes(value), self.owned(value), self.plan.changes(var));
        let let_name = self.bound_name(var, &name, mutable);

        vec![match is_first {
            true => StmtKind::Let { mutable, name: let_name, ty, value: Some(value) },
            false if computes => StmtKind::compute(Expr::Name(name), value),
            false => StmtKind::Assign { place: Expr::Name(name), value },
        }]
    }

    /// The first line of a variable that owns nothing: it holds the pieces of a text, or looks into something.
    fn lent_line(&mut self, var: VarId, value: &program::Expr) -> Option<StmtKind> {
        if self.plan.holds_pieces(var) {
            if let Some(pieces) = self.pieces(value) {
                let name = self.plan.rust(var);
                return Some(StmtKind::Let { mutable: false, name, ty: None, value: Some(pieces) });
            }
        }
        self.look(var, value)
    }

    /// Prefixes an unused immutable local with `_` when the function has no `rust:` block.
    fn bound_name(&self, var: VarId, name: &str, mutable: bool) -> String {
        let unused = !self.plan.has_rust() && !self.plan.is_used(var) && !mutable;
        if unused && !name.starts_with('_') {
            format!("_{name}")
        } else {
            name.to_owned()
        }
    }

    /// `let (a, b) = value;`.
    pub fn unpacked(&mut self, slot: &Slot, value: &program::Expr) -> StmtKind {
        let ty = needs_size(value).then(|| owned(&value.ty));
        let value = Some(self.owned(value));
        StmtKind::Let { mutable: false, name: self.slot_pattern(slot), ty, value }
    }

    /// The pattern for the parts of a tuple that somebody has.
    fn slot_pattern(&self, slot: &Slot) -> String {
        match slot {
            Slot::One(var) if !self.plan.is_used(*var) => "_".to_owned(),
            Slot::One(var) if self.plan.changes(*var) => format!("mut {}", self.plan.rust(*var)),
            Slot::One(var) => self.plan.rust(*var),
            Slot::Several(slots) => {
                in_tuple(slots.iter().map(|slot| self.slot_pattern(slot)).collect())
            }
        }
    }

    /// `of[first], of[second] = of[second], of[first]`.
    pub fn swapped(
        &mut self,
        of: &program::Expr,
        first: &program::Expr,
        second: &program::Expr,
        span: Span,
    ) -> Vec<StmtKind> {
        let given = vec![self.plain(first), self.plain(second), self.line(span)];
        let (lines, given) = self.before(of, &[first, second], given, false);

        let args = std::iter::once(self.lend(of)).chain(given).collect();
        let swap = StmtKind::Value(self.help(Helper::Swap, args));
        lines.into_iter().map(|line| line.kind).chain([swap]).collect()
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
        if let Some(lines) = self.renewed(place, value) {
            return lines;
        }
        if let ExprKind::Entry { of, key } = &place.kind {
            let given = vec![self.owned(key), self.owned(value)];
            let (lines, given) = self.before(of, &[key, value], given, of.is_direct());

            let insert = self.place(of).expr.method("insert", given);
            let lines = lines.into_iter().map(|line| line.kind);
            return lines.chain([StmtKind::Value(insert)]).collect();
        }

        if let ExprKind::Slice { of, from, to, step } = &place.kind {
            return self.put_slice(
                of,
                from.as_deref(),
                to.as_deref(),
                step.as_deref(),
                value,
                place.span,
            );
        }

        let computes = computes(value);
        let value = self.owned(value);
        let target = self.place(place);
        let place = match target.rep {
            Rep::MutRef => target.expr.deref(),
            _ => target.expr,
        };
        vec![match computes {
            true => StmtKind::compute(place, value),
            false => StmtKind::Assign { place, value },
        }]
    }

    /// `del place`, where the place is an entry of a dict or a slice of a list.
    pub fn delete(&mut self, place: &program::Expr) -> Vec<StmtKind> {
        if let ExprKind::Slice { of, from, to, step } = &place.kind {
            return self.delete_slice(
                of,
                from.as_deref(),
                to.as_deref(),
                step.as_deref(),
                place.span,
            );
        }

        let ExprKind::Entry { of, key } = &place.kind else {
            unreachable!("only an entry of a dict or a slice of a list is deleted");
        };

        let removed = self.removed(of, key, place.span);
        vec![StmtKind::Value(removed)]
    }

    /// `of[from:to:step] = value`.
    fn put_slice(
        &mut self,
        of: &program::Expr,
        from: Option<&program::Expr>,
        to: Option<&program::Expr>,
        step: Option<&program::Expr>,
        value: &program::Expr,
        span: Span,
    ) -> Vec<StmtKind> {
        let (lines, mut bounds, values) = self.slice_args(of, from, to, step, Some(value));
        let target = self.lend(of);
        bounds.insert(0, target);
        bounds.push(values.expect("slice assignment has values"));
        bounds.push(self.line(span));

        let call = StmtKind::Value(self.help(Helper::SliceSet, bounds));
        lines.into_iter().map(|line| line.kind).chain([call]).collect()
    }

    /// `del of[from:to:step]`.
    fn delete_slice(
        &mut self,
        of: &program::Expr,
        from: Option<&program::Expr>,
        to: Option<&program::Expr>,
        step: Option<&program::Expr>,
        span: Span,
    ) -> Vec<StmtKind> {
        let (lines, mut bounds, _) = self.slice_args(of, from, to, step, None);
        let target = self.lend(of);
        bounds.insert(0, target);
        bounds.push(self.line(span));

        let call = StmtKind::Value(self.help(Helper::SliceDel, bounds));
        lines.into_iter().map(|line| line.kind).chain([call]).collect()
    }

    /// Evaluates slice bounds (and optional replacement list) safely before mutably borrowing `of`.
    fn slice_args(
        &mut self,
        of: &program::Expr,
        from: Option<&program::Expr>,
        to: Option<&program::Expr>,
        step: Option<&program::Expr>,
        value: Option<&program::Expr>,
    ) -> (Vec<crate::lower::forms::Stmt>, Vec<Expr>, Option<Expr>) {
        let mut used = Vec::new();
        let mut given = Vec::new();
        for expr in [from, to, step].into_iter().flatten() {
            used.push(expr);
            given.push(self.plain(expr));
        }
        if let Some(val) = value {
            used.push(val);
            given.push(self.owned(val));
        }

        let (lines, taken) = self.before(of, &used, given, false);
        let mut iter = taken.into_iter();
        let opt = |bound: Option<&program::Expr>, iter: &mut std::vec::IntoIter<Expr>| match bound {
            Some(_) => Expr::call("Some", iter.next().expect("bound matches")),
            None => Expr::name("None"),
        };
        let bounds = vec![opt(from, &mut iter), opt(to, &mut iter), opt(step, &mut iter)];
        (lines, bounds, value.map(|_| iter.next().expect("value matches")))
    }

    /// The value of an entry that is taken out of a dict.
    pub fn removed(&mut self, of: &program::Expr, key: &program::Expr, span: Span) -> Expr {
        let key = self.key(key);
        let of = self.lend(of);
        let line = self.line(span);
        self.help(Helper::Remove, vec![of, key, line])
    }
}

/// `(a, b)`, or `(a,)` for one part.
pub fn in_tuple(parts: Vec<String>) -> String {
    match parts.as_slice() {
        [only] => format!("({only},)"),
        parts => format!("({})", parts.join(", ")),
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

/// Whether Rust may work out a value after it looked at the place that gets it. Ints say where they do not fit.
pub fn computes(value: &program::Expr) -> bool {
    value.ty == Type::Float && !value.does_something()
}
