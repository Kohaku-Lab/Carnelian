//! Parts of something that get a value.

mod slices;
mod writeback;

use crate::check::checker::Checker;
use crate::check::sharing::{Change, Step};
use crate::check::values::{as_it_is, widened};
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Op, Role, StmtKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::builtins::Method;
use crate::types::{Size, Type};

impl Checker {
    /// `place = value`. The value is worked out first, as in Python.
    pub fn put(&mut self, place: &tree::Expr, value: &tree::Expr) -> Vec<StmtKind> {
        if let Some(lines) = self.put_item(place, value) {
            return lines;
        }
        if let tree::ExprKind::Slice { of, from, to, step } = &place.kind {
            return self.put_slice(of, from, to, step, value, place.span);
        }
        let target = self.value_to_change(place);
        if target.ty == Type::Broken {
            self.value(value);
            return vec![];
        }

        let ty = target.ty.clone();
        let value = self.expected(value, &ty, |given| {
            format!("`{}` is {ty}, and this is {given}", write_value(place))
        });
        self.put_into(target, value, place, false)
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
        self.not_everywhere(place);

        // A list gets longer where it is, and its other names see it.
        let target = self.value_to_change(place);
        if let (Type::List(_), Op::Add) = (&target.ty, op) {
            return vec![StmtKind::Value(self.extended(target, place, value))];
        }
        if let Type::Set(_) = &target.ty {
            return self.set_updated(target, place, op, value);
        }
        if let Type::Dict(..) = &target.ty {
            return self.dict_updated(target, place, op, value);
        }

        if target.ty == Type::Broken {
            self.value(value);
            return vec![];
        }
        if let tree::ExprKind::Name(text) = &place.kind {
            let name = tree::Name { text: text.clone(), span: place.span };
            let sum = match target.ty {
                Type::Sized(size) => in_size(size, sum),
                _ => sum,
            };
            return vec![self.assign(&name, None, &sum)];
        }

        // The place is found once.
        let mut lines = Vec::new();
        let target = self.found_once(target, &mut lines);
        let right = self.value(value);
        self.stays_there(&target, &right);
        let (kind, ty) = self.calculated(op, widened(target.clone()), right, span);
        if target.ty.widened() == &ty && target.ty != ty {
            let inner = Box::new(Expr { kind, ty, span });
            let made = Expr { kind: ExprKind::Narrowed(inner), ty: target.ty.clone(), span };
            lines.extend(self.put_into(target, made, place, true));
            return lines;
        }

        if !target.ty.takes(&ty) {
            let message = format!("`{}` is {}, and this gives {ty}", write_value(place), target.ty);
            self.wrong(Kind::Type, span, message);
        }

        lines.extend(self.put_into(target, Expr { kind, ty, span }, place, true));
        lines
    }

    /// `target |= value`, where the target is a set. It gets more where it is, and its other names see
    /// that.
    fn set_updated(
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
    fn dict_updated(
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

    /// Checks that what changes is no value of the whole file.
    fn not_everywhere(&mut self, place: &tree::Expr) {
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
        self.change(&of.clone(), Change::Itself, &written, place.span);
        vec![StmtKind::Delete(target)]
    }

    /// The value at a place that is to be changed. An entry of a dict may not be there yet.
    pub fn value_to_change(&mut self, place: &tree::Expr) -> Expr {
        let target = as_it_is(self.value(place));

        let is_fixed = match &target.kind {
            ExprKind::Part { .. } => true,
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

            (ExprKind::ClassConst { of, name }, ty) => {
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
        let of = match &target.kind {
            ExprKind::Field { of, .. }
            | ExprKind::Index { of, .. }
            | ExprKind::Entry { of, .. } => (**of).clone(),
            _ => return vec![],
        };

        let (step, how) = match &target.kind {
            ExprKind::Field { name, .. } => (Step::Field(name.clone()), Change::Itself),
            ExprKind::Entry { .. } if is_there => (Step::Item, Change::Entry),
            ExprKind::Entry { key, .. } => match key.kind {
                ExprKind::Local(var) if !self.vars[var].changes => {
                    (Step::Item, Change::EntryOf(var))
                }
                _ => (Step::Item, Change::Itself),
            },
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

/// `size(value)`.
fn in_size(size: Size, value: tree::Expr) -> tree::Expr {
    let span = value.span;
    let callee = Box::new(tree::Expr { kind: tree::ExprKind::Name(size.name().to_owned()), span });
    let args = vec![tree::Arg { name: None, value }];
    tree::Expr { kind: tree::ExprKind::Call { callee, args }, span }
}

/// How the program writes what a place is a part of.
fn written_before(place: &tree::Expr) -> String {
    match &place.kind {
        tree::ExprKind::Attribute { of, .. } | tree::ExprKind::Index { of, .. } => write_value(of),
        _ => write_value(place),
    }
}
