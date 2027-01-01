//! `place op= value`.

use crate::check::checker::Checker;
use crate::check::values::{as_it_is, fitted, widened};
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Made, Op, Role, StmtKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::{Size, Type};

impl Checker {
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
        let target = as_it_is(self.value(place));
        if let Some(lines) = self.update_item(&target, place, (op, value), span) {
            return lines;
        }

        if self.updates_outer(&target, place, (op, value), span) {
            return vec![];
        }

        // A list gets longer where it is, and its other names see it.
        let target = self.change_target(target, place);
        let is_name = matches!(place.kind, tree::ExprKind::Name(_));
        let is_repeated = matches!((&target.ty, op), (Type::List(_), Op::Multiply));
        if target.ty != Type::Broken && (!is_name || is_repeated) {
            return self.update_once(target, place, (op, value), span);
        }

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

        self.update_place(target, place, op, value, span)
    }

    /// A class subscript evaluates the receiver and key before reading the old value.
    fn update_item(
        &mut self,
        target: &Expr,
        place: &tree::Expr,
        (op, rhs): (Op, &tree::Expr),
        span: Span,
    ) -> Option<Vec<StmtKind>> {
        let ExprKind::CallMethod { of, name, args, .. } = &target.kind else { return None };
        if name != "__getitem__" || !matches!(place.kind, tree::ExprKind::Index { .. }) {
            return None;
        }
        self.method_of(&of.ty, "__setitem__")?;

        let mut lines = Vec::new();
        let receiver = self.item_input("container", *of.clone(), &mut lines);
        let raw = match args.first()? {
            Expr { kind: ExprKind::Open { value, .. }, .. } => value.as_ref(),
            key => key,
        };
        let key = self.item_input("key", raw.clone(), &mut lines);
        let read = self.special(&receiver, name, vec![key.clone()], place.span)?;

        let old = self.item_input("old", read, &mut lines);
        let value = match (&old.ty, op) {
            (Type::List(_), Op::Add | Op::Multiply) | (Type::Dict(..) | Type::Set(_), _) => {
                lines.extend(self.update_once(old.clone(), place, (op, rhs), span));
                old
            }
            _ => {
                let right = self.value(rhs);
                let value = self.renewed_value(&old, place, (op, right), span);
                self.item_input("updated", value, &mut lines)
            }
        };

        self.item_change(of);
        let put = self.special(&receiver, "__setitem__", vec![key, value], place.span)?;
        lines.push(StmtKind::Value(put));
        Some(lines)
    }

    /// A setter changes the original place, even when called through a saved handle.
    pub fn item_change(&mut self, of: &Expr) {
        if !of.is_temporary() && self.need_place(of) {
            self.change_by_call(of, of.span);
        }
    }

    /// The result of one evaluation, to be used after the next one.
    pub fn item_input(&mut self, name: &str, value: Expr, lines: &mut Vec<StmtKind>) -> Expr {
        let var = self.variable(name, value.ty.clone(), Role::Waiting, value.span);
        let local = self.local(var, value.span);
        lines.push(StmtKind::Set { var, value, is_first: true });
        local
    }

    /// Says that `op=` gives a name of the function around this one no new value, if it is one. Python takes such a name
    /// for one of this function, which has no value yet, also where a list would only get longer.
    fn updates_outer(
        &mut self,
        target: &Expr,
        place: &tree::Expr,
        (op, value): (Op, &tree::Expr),
        span: Span,
    ) -> bool {
        let tree::ExprKind::Name(text) = &place.kind else { return false };
        if target.ty == Type::Broken || !self.is_of_outer(target) {
            return false;
        }

        let message = format!("a function in another one gives `{text}` no new value");
        let given = write_value(value);
        let call = |name: &str| ("change the one that is there", format!("{text}.{name}({given})"));
        let (means, write) = match (&target.ty, op) {
            (Type::List(_), Op::Add) => call("extend"),
            (Type::Set(_) | Type::Dict(..), Op::Either) => call("update"),
            (Type::Set(_), Op::Both) => call("intersection_update"),
            (Type::Set(_), Op::Subtract) => call("difference_update"),
            (Type::Set(_), Op::Differ) => call("symmetric_difference_update"),

            _ => {
                let (left, right) = (Box::new(place.clone()), Box::new(value.clone()));
                let sum = tree::Expr { kind: tree::ExprKind::Binary { op, left, right }, span };
                ("give it back", format!("return {}", write_value(&sum)))
            }
        };
        self.wrong_type(span, message, means, write);
        true
    }

    /// Whether a variable belongs to the function around the one at hand.
    fn is_of_outer(&self, target: &Expr) -> bool {
        let var = target.root();
        self.sealed.zip(var).is_some_and(|(first, var)| var < first)
    }

    /// Updates a field, index, or dict entry in place with `op=`.
    fn update_place(
        &mut self,
        target: Expr,
        place: &tree::Expr,
        op: Op,

        value: &tree::Expr,
        span: Span,
    ) -> Vec<StmtKind> {
        let mut lines = Vec::new();
        let slot = known(&target);
        let right = self.value(value);
        let target = self.found_once(target, &mut lines);

        let made = self.renewed_value(&target, place, (op, right), span);
        let (target, made) = match slot {
            Some(inner) => {
                let made = fitted(made, &inner.ty);
                (self.found_once(inner, &mut lines), made)
            }
            None => (target, made),
        };
        lines.extend(self.put_into(target, made, place));
        lines
    }

    /// The same as a line of its own. `old` is what is there, and the steps look for its place once.
    fn update_once(
        &mut self,
        target: Expr,
        place: &tree::Expr,
        (op, value): (Op, &tree::Expr),

        span: Span,
    ) -> Vec<StmtKind> {
        let old = match target.kind {
            ExprKind::Local(var) => var,
            _ => self.variable("old", target.ty.clone(), Role::Local, target.span),
        };
        let it = self.local(old, target.span);

        let lines = match (&target.ty, op) {
            (Type::List(_), Op::Add) => vec![StmtKind::Value(self.extended(it, place, value))],
            (Type::List(_), Op::Multiply) => {
                let count = self.value(value);
                self.calculated(op, it, count.clone(), span);
                return vec![StmtKind::Update { place: target, old, made: Made::Repeated(count) }];
            }
            (Type::Set(_), _) => self.set_updated(it, place, op, value),
            (Type::Dict(..), _) => self.dict_updated(it, place, op, value),

            _ => {
                let right = self.value(value);
                let made = self.renewed_value(&it, place, (op, right), span);
                let (target, made) = match known(&target) {
                    Some(inner) => (inner.clone(), fitted(made, &inner.ty)),
                    None => (target.clone(), made),
                };
                self.put_into(target, made, place)
            }
        };

        let made = lines.into_iter().next().and_then(|line| match line {
            StmtKind::Value(call) => Some(Made::InPlace(call)),
            StmtKind::Put { value, .. } => Some(Made::Another(value)),
            _ => None,
        });
        made.map(|made| StmtKind::Update { place: target, old, made }).into_iter().collect()
    }

    /// `old op value`, which has to be of the type that the place has.
    fn renewed_value(
        &mut self,
        target: &Expr,
        place: &tree::Expr,
        (op, right): (Op, Expr),
        span: Span,
    ) -> Expr {
        let (kind, ty) = self.calculated(op, widened(target.clone()), right, span);

        if target.ty.widened() == &ty && target.ty != ty {
            let inner = Box::new(Expr { kind, ty, span });
            Expr { kind: ExprKind::Narrowed(inner), ty: target.ty.clone(), span }
        } else {
            if !target.ty.takes(&ty) {
                let message =
                    format!("`{}` is {}, and this gives {ty}", write_value(place), target.ty);
                self.wrong(Kind::Type, span, message);
            }

            Expr { kind, ty, span }
        }
    }
}

/// The place of a value that is known to be there, which may hold none.
fn known(target: &Expr) -> Option<Expr> {
    match &target.kind {
        ExprKind::Known(inner) => Some((**inner).clone()),
        _ => None,
    }
}

/// `size(value)`.
fn in_size(size: Size, value: tree::Expr) -> tree::Expr {
    let span = value.span;
    let callee = Box::new(tree::Expr { kind: tree::ExprKind::Name(size.name().to_owned()), span });
    let args = vec![tree::Arg { name: None, value }];
    tree::Expr { kind: tree::ExprKind::Call { callee, args }, span }
}
