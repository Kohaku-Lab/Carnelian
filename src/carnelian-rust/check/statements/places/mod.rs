//! Parts of something that get a value.

mod collections;
mod hints;
mod slices;
mod updates;
mod writeback;

use crate::check::checker::Checker;
use crate::check::sharing::{Change, Step};
use crate::check::values::as_it_is;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Role, StmtKind};
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::Type;

impl Checker {
    /// `place = value`. The value is worked out first, as in Python.
    pub fn put(&mut self, place: &tree::Expr, value: &tree::Expr) -> Vec<StmtKind> {
        if let Some(lines) = self.put_item(place, value) {
            return lines;
        }
        if let tree::ExprKind::Slice { of, from, to, step } = &place.kind {
            return self.put_slice(of, from, to, step, value, place.span);
        }

        let before = self.found.len();
        let target = match self.value_to_change(place) {
            Expr { kind: ExprKind::Known(inner), .. } => *inner,
            target => target,
        };
        let ty = &target.ty;
        let value = self.expected(value, ty, |given| {
            format!("`{}` is {ty}, and this is {given}", write_value(place))
        });

        match &target.kind {
            ExprKind::Entry { of, key } => self.infer_entry(of, key, &value.ty),
            ExprKind::Index { of, .. } => self.infer_member(of, &value),
            _ => {}
        }
        if *ty == Type::Broken {
            return vec![];
        }
        if let ExprKind::Entry { of, .. } | ExprKind::Index { of, .. } = &target.kind {
            self.collection_origin(of, before, place.span.start);
        }
        self.put_into(target, value, place, false)
    }

    /// Checks that what changes is no value of the whole file.
    pub(super) fn not_everywhere(&mut self, place: &tree::Expr) {
        if let tree::ExprKind::Name(text) = &place.kind {
            self.is_not_const(&tree::Name { text: text.clone(), span: place.span });
        }
    }

    /// `del place`.
    pub fn delete(&mut self, place: &tree::Expr) -> Vec<StmtKind> {
        let target = self.value(place);

        if let ExprKind::Slice { of, .. } = &target.kind {
            return self.delete_slice(of, target.clone(), place);
        }

        let ExprKind::Entry { of, .. } = &target.kind else {
            if target.ty != Type::Broken {
                let message =
                    "only an entry of a dict or a slice of a list can be deleted".to_owned();
                let (means, write) = match &target.kind {
                    ExprKind::Index { of, .. } if of.ty == Type::Str => {
                        ("make a new text instead", "text[:at] + text[at + 1:]")
                    }
                    ExprKind::Index { .. } => ("take it out of the list", "xs.pop(at)"),
                    _ => ("how it is written", "del d[key]"),
                };

                self.wrong_type(place.span, message, means, write.to_owned());
            }
            return vec![];
        };

        let written = written_before(place);
        self.change(&of.clone(), Change::Removal, &written, place.span);
        vec![StmtKind::Delete(target)]
    }

    /// The value at a place that is to be changed. An entry of a dict may not be there yet.
    pub fn value_to_change(&mut self, place: &tree::Expr) -> Expr {
        let target = as_it_is(self.value(place));

        let is_fixed = match &target.kind {
            ExprKind::Part { of, .. } => !matches!(&of.ty, Type::Rust(one) if one.can_change),
            ExprKind::Index { of, .. } => matches!(of.ty, Type::Bytes | Type::Str),
            _ => false,
        };
        if target.ty == Type::Broken || (!is_fixed && target.is_place()) {
            return target;
        }

        let message = match (&target.kind, &target.ty) {
            (ExprKind::Part { .. }, _) => "a tuple never changes; make a new one",
            (ExprKind::Index { of, .. }, _) if of.ty == Type::Str => {
                "a str never changes; make a new one"
            }
            (ExprKind::Index { .. }, Type::Int) => "bytes never change; make new ones",

            (ExprKind::ClassConst { of, name, .. }, ty) => {
                self.refused_class_const_write(of, name, ty, place.span);
                return self.broken_at(place.span);
            }
            (ExprKind::Const(_) | ExprKind::Rust(_) | ExprKind::Field { .. }, _) => {
                self.need_place(&target);
                return self.broken_at(place.span);
            }
            _ => "this has no name, so nobody would see the change",
        };
        self.wrong(Kind::Type, place.span, message);
        self.broken_at(place.span)
    }

    /// Puts a value into a part of something. `is_there` says that this has one already.
    pub fn put_into(
        &mut self,
        target: Expr,
        value: Expr,
        written: &tree::Expr,
        is_there: bool,
    ) -> Vec<StmtKind> {
        if self.read_only_field(&target, written.span) {
            return vec![];
        }
        let of = match &target.kind {
            ExprKind::Field { of, .. }
            | ExprKind::Part { of, .. }
            | ExprKind::Index { of, .. }
            | ExprKind::Entry { of, .. } => (**of).clone(),
            _ => return vec![],
        };

        let (step, how) = match &target.kind {
            ExprKind::Field { name, .. } => (Step::Field(name.clone()), Change::Itself),
            ExprKind::Part { at, .. } => (Step::Field(at.to_string()), Change::Itself),
            ExprKind::Entry { key, .. } => {
                let key = match key.kind {
                    ExprKind::Local(var) if !self.vars[var].changes => Some(var),
                    _ => None,
                };
                (Step::Item, Change::Entry { key, exists: is_there })
            }
            _ => (Step::Item, Change::Itself),
        };

        self.change(&of, how, &written_before(written), written.span);
        if let ExprKind::Entry { key, .. } = &target.kind {
            if key.ty.can_change() {
                self.store(&of, &Step::Key, key);
            }
        }
        self.store(&of, &step, &value);
        self.replaced(&target, true);

        if let ExprKind::Field { name, .. } = &target.kind {
            let has_value = matches!(value.kind, ExprKind::Some(_));
            self.invalidate_field(&of, name, &target, has_value);
        }
        vec![StmtKind::Put { place: target, value }]
    }

    /// The same place with each computed index or key evaluated once.
    pub fn found_once(&mut self, mut place: Expr, lines: &mut Vec<StmtKind>) -> Expr {
        if place.inserts_entry() {
            let var = self.variable("entry", place.ty.clone(), Role::Waiting, place.span);
            self.borrow_entry(var, &place);
            self.land(var, &place);
            let local = self.local(var, place.span);
            lines.push(StmtKind::Set { var, value: place, is_first: true });
            return local;
        }

        match &mut place.kind {
            ExprKind::Field { of, .. } | ExprKind::Part { of, .. } | ExprKind::Known(of) => {
                let inner = self.found_once((**of).clone(), lines);
                **of = inner;
            }
            ExprKind::Index { of, at: key } | ExprKind::Entry { of, key } => {
                let inner = self.found_once((**of).clone(), lines);
                **of = inner;

                if key.may_act_or_stop() {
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
