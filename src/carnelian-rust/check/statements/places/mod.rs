//! Parts of something that get a value.

mod collections;
mod slices;
mod updates;
mod writeback;

use crate::check::checker::Checker;
use crate::check::failing::Accepts;
use crate::check::values::as_it_is;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Role, StmtKind};
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::Type;

impl Checker {
    /// `place = value`. The value is worked out first, as in Python.
    pub fn put(&mut self, place: &tree::Expr, value: &tree::Expr) -> Vec<StmtKind> {
        if let tree::ExprKind::Slice { of, from, to, step } = &place.kind {
            return self.put_slice(of, from, to, step, value, place.span);
        }

        let before = self.found.len();
        let target = if let tree::ExprKind::Index { of, at } = &place.kind {
            let receiver = self.index_receiver(of);
            if let Some(lines) = self.put_item(&receiver, at, value, place.span) {
                return lines;
            }

            let indexed = self.index_on(receiver, at, of.span.to(at.span));
            let target = self.checked_value(place, indexed, None, false);
            self.change_target(target, place)
        } else {
            self.value_to_change(place)
        };
        self.put_checked(target, place, value, before)
    }

    /// Assigns a value to the checked target.
    fn put_checked(
        &mut self,
        target: Expr,
        place: &tree::Expr,
        value: &tree::Expr,
        before: usize,
    ) -> Vec<StmtKind> {
        let target = match target {
            Expr { kind: ExprKind::Known(inner), .. } => *inner,
            target => target,
        };
        let ty = &target.ty;
        let value = self.expected(value, ty, |given| {
            format!("`{}` is {ty}, and this is {given}", write_value(place))
        });

        if !self.callback_issues.is_empty() {
            let written = write_value(place);

            let receives = match &target.kind {
                ExprKind::Index { .. } => Accepts::Item(true),
                ExprKind::Field { of, name } => Accepts::Field(
                    of.ty.key().unwrap_or(&written),
                    name,
                    !of.ty.key().is_some_and(|key| key.contains("::")),
                ),
                _ => Accepts::Name(&written),
            };
            self.callback_at(&value, ty, receives);
        }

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
        self.put_into(target, value, place)
    }

    /// Checks that what changes is no value of the whole file.
    pub(super) fn not_everywhere(&mut self, place: &tree::Expr) {
        if let tree::ExprKind::Name(text) = &place.kind {
            self.is_not_const(&tree::Name { text: text.clone(), span: place.span });
        }
    }

    /// `del place`.
    pub fn delete(&mut self, place: &tree::Expr) -> Vec<StmtKind> {
        if let tree::ExprKind::Tuple(parts) = &place.kind {
            return parts.iter().flat_map(|p| self.delete(p)).collect();
        }
        let target = self.value(place);
        if self.property_write(&target) {
            return vec![];
        }

        if let ExprKind::Slice { of, .. } = &target.kind {
            return self.delete_slice(of, target.clone(), place);
        }

        let owner = match &target.kind {
            ExprKind::Entry { of, .. } => Some(of),
            ExprKind::Index { of, .. } if matches!(of.ty, Type::List(_)) => Some(of),
            _ => None,
        };

        let Some(of) = owner else {
            if target.ty != Type::Broken {
                self.cannot_delete(&target, place);
            }
            return vec![];
        };

        self.change(&of.clone(), place.span);
        vec![StmtKind::Delete(target)]
    }

    /// Explains why `del place` cannot remove `target`.
    fn cannot_delete(&mut self, target: &Expr, place: &tree::Expr) {
        let only = "only an entry of a dict or a slice of a list can be deleted";
        let (message, means, write) = match &target.kind {
            ExprKind::Local(_) => (
                "a local name stays in scope and cannot be deleted",
                "use an optional value instead",
                format!("{} = None", write_value(place)),
            ),

            ExprKind::Field { .. } => (
                "an object always has its declared fields; a field cannot be deleted",
                "make the field optional and clear it",
                format!("{} = None", write_value(place)),
            ),

            ExprKind::Index { of, .. } if of.ty == Type::Str => {
                (only, "make a new text instead", "text[:at] + text[at + 1:]".to_owned())
            }
            _ => (only, "how it is written", "del d[key]".to_owned()),
        };

        self.wrong_type(place.span, message.to_owned(), means, write);
    }

    /// The value at a place that is to be changed. An entry of a dict may not be there yet.
    pub fn value_to_change(&mut self, place: &tree::Expr) -> Expr {
        let target = self.value(place);
        self.change_target(target, place)
    }

    /// A place already read, checked for assignment.
    fn change_target(&mut self, target: Expr, place: &tree::Expr) -> Expr {
        let target = as_it_is(target);
        if self.property_write(&target) {
            return self.broken_at(place.span);
        }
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
            (ExprKind::Rust(call), _) if Self::read_only_index(call) => {
                "this item is read-only; update it through a method of the object"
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

    /// Puts a value into a part of something.
    pub fn put_into(&mut self, target: Expr, value: Expr, written: &tree::Expr) -> Vec<StmtKind> {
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

        self.change(&of, written.span);
        if let ExprKind::Field { .. } = &target.kind {
            let has_value = matches!(value.kind, ExprKind::Some(_));
            self.invalidate_field(&target, has_value);
        }
        vec![StmtKind::Put { place: target, value }]
    }

    /// The same place with each computed index or key evaluated once.
    pub fn found_once(&mut self, mut place: Expr, lines: &mut Vec<StmtKind>) -> Expr {
        if place.inserts_entry() {
            let var = self.variable("entry", place.ty.clone(), Role::Waiting, place.span);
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
