//! Parts of something that get a value.

use crate::check::checker::Checker;
use crate::check::sharing::{Change, Step};
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Op, Role, StmtKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::Type;

impl Checker {
    /// `place = value`. The value is worked out first, as in Python.
    pub fn put(&mut self, place: &tree::Expr, value: &tree::Expr) -> Vec<StmtKind> {
        let target = self.value_to_change(place);
        if target.ty == Type::Broken {
            self.value(value);
            return vec![];
        }

        let ty = target.ty.clone();
        let value = self.expected(value, &ty, |given| {
            format!("`{}` is {ty}, and this is {given}", write_value(place))
        });
        self.put_into(target, value, place)
    }

    /// `place op= value`.
    pub fn update(
        &mut self,
        place: &tree::Expr,
        op: Op,
        value: &tree::Expr,
        span: Span,
    ) -> Vec<StmtKind> {
        let (left, right) = (Box::new(place.clone()), Box::new(value.clone()));
        let sum = tree::Expr { kind: tree::ExprKind::Binary { op, left, right }, span };

        // A list gets longer where it is, and its other names see it.
        let target = self.value_to_change(place);
        if let (Type::List(_), Op::Add) = (&target.ty, op) {
            return vec![StmtKind::Value(self.extended(target, place, value))];
        }

        if target.ty == Type::Broken {
            self.value(value);
            return vec![];
        }
        if let tree::ExprKind::Name(text) = &place.kind {
            let name = tree::Name { text: text.clone(), span: place.span };
            return vec![self.assign(&name, None, &sum)];
        }

        // The place is found once.
        let mut lines = Vec::new();
        let target = self.found_once(target, &mut lines);
        let right = self.value(value);
        self.stays_there(&target, &right);
        let (kind, ty) = self.calculated(op, target.clone(), right, span);
        if !target.ty.takes(&ty) {
            let message = format!("`{}` is {}, and this gives {ty}", write_value(place), target.ty);
            self.wrong(Kind::Type, span, message);
        }

        lines.extend(self.put_into(target, Expr { kind, ty, span }, place));
        lines
    }

    /// `del place`.
    pub fn delete(&mut self, place: &tree::Expr) -> Vec<StmtKind> {
        let target = self.value(place);

        let ExprKind::Entry { of, .. } = &target.kind else {
            if target.ty != Type::Broken {
                let message = "only an entry of a dict can be deleted".to_owned();
                let (means, write) = match target.kind {
                    ExprKind::Index { .. } => ("take it out of the list", "xs.pop(at)"),
                    _ => ("how it is written", "del d[key]"),
                };
                self.wrong_type(place.span, message, means, write.to_owned());
            }
            return vec![];
        };

        let written = written_before(place);
        self.change(&of.clone(), Change::Itself, &written, place.span);
        vec![StmtKind::Delete(target)]
    }

    /// The value at a place that is to be changed. An entry of a dict may not be there yet.
    fn value_to_change(&mut self, place: &tree::Expr) -> Expr {
        let target = self.value(place);

        if target.ty != Type::Broken && !target.is_place() {
            let message = "this has no name, so nobody would see the change";
            self.wrong(Kind::Type, place.span, message);
            return self.broken_at(place.span);
        }
        target
    }

    /// Puts a value into a part of something.
    fn put_into(&mut self, target: Expr, value: Expr, written: &tree::Expr) -> Vec<StmtKind> {
        let of = match &target.kind {
            ExprKind::Field { of, .. }
            | ExprKind::Index { of, .. }
            | ExprKind::Entry { of, .. } => (**of).clone(),
            _ => return vec![],
        };

        let (step, how) = match &target.kind {
            ExprKind::Field { name, .. } => (Step::Field(name.clone()), Change::Itself),
            ExprKind::Entry { .. } => (Step::Item, Change::Entry),
            _ => (Step::Item, Change::Itself),
        };
        self.change(&of, how, &written_before(written), written.span);
        self.store(&of, &step, &value);
        self.replaced(&target, true);
        vec![StmtKind::Put { place: target, value }]
    }

    /// The same place, where numbers and keys that take work have a variable. The lines before it
    /// give them their values.
    fn found_once(&mut self, mut place: Expr, lines: &mut Vec<StmtKind>) -> Expr {
        match &mut place.kind {
            ExprKind::Field { of, .. } => {
                let inner = self.found_once((**of).clone(), lines);
                **of = inner;
            }
            ExprKind::Index { of, at: key } | ExprKind::Entry { of, key } => {
                let inner = self.found_once((**of).clone(), lines);
                **of = inner;

                if key.does_something() {
                    let (ty, span) = (key.ty.clone(), key.span);
                    let var = self.variable("at", ty, Role::Local, span);
                    let value = std::mem::replace(&mut **key, self.local(var, span));
                    lines.push(StmtKind::Set { var, value, is_first: true });
                }
            }
            _ => {}
        }
        place
    }
}

/// How the program writes what a place is a part of.
fn written_before(place: &tree::Expr) -> String {
    match &place.kind {
        tree::ExprKind::Attribute { of, .. } | tree::ExprKind::Index { of, .. } => write_value(of),
        _ => write_value(place),
    }
}
