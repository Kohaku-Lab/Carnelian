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
        if let Some(lines) = self.set_cursor_or_take(var, value, is_first) {
            return lines;
        }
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
            if let Some(lines) = self.longer(var, value).or_else(|| self.take_local(var, value)) {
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

    /// Lowers mutable cursor reborrows (`let mut cur = ...`) and Form A relink `.take()` inits.
    fn set_cursor_or_take(
        &mut self,
        var: VarId,
        value: &program::Expr,
        is_first: bool,
    ) -> Option<Vec<StmtKind>> {
        let name = self.plan.rust(var);
        if self.plan.cursors.contains(&var) {
            let rhs = self.lend(value);
            if !is_first {
                return Some(vec![StmtKind::Assign { place: Expr::Name(name), value: rhs }]);
            }

            self.reps[var] = Rep::MutRef;
            return Some(vec![StmtKind::Let { mutable: true, name, ty: None, value: Some(rhs) }]);
        }

        if is_first && self.plan.relinks.iter().any(|r| r.take_var == Some(var)) {
            let taken = self.place(value).expr.method("take", vec![]);
            let rhs = match self.is_boxed_field(value) {
                true => unbox_option(taken),
                false => taken,
            };
            return Some(vec![StmtKind::Let { mutable: true, name, ty: None, value: Some(rhs) }]);
        }
        None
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

        if let Some(lines) = self.put_boxed_take(place, value) {
            return lines;
        }

        let computes = computes(value);
        let value = self.box_arg(value, self.is_boxed_field(place));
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

/// Unboxes `Option<Box<T>>` to `Option<T>` via `.map(|one| *one)`.
pub fn unbox_option(expr: Expr) -> Expr {
    let unbox = Expr::Closure {
        params: vec!["one".to_owned()],
        value: Box::new(Expr::name("one").deref()),
    };
    expr.method("map", vec![unbox])
}
