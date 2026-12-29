//! `a, b = value`.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::check::sharing::{Change, Nodes, Step};
use crate::check::values::fitted;
use crate::diagnostics::Kind;
use crate::program::{Expr, Role, Slot, StmtKind};
use crate::source::Span;
use crate::syntax::tree::{self, ExprKind as Written};
use crate::syntax::write_value;
use crate::types::Type;

/// A part that waits until all of them are there.
type Waiting<'a> = Vec<(&'a tree::Expr, Expr)>;

impl Checker {
    /// `target = value`, where the target is a tuple of places.
    pub fn unpack(
        &mut self,
        target: &tree::Expr,
        rest: Option<usize>,
        value: &tree::Expr,
    ) -> Vec<StmtKind> {
        self.are_different(target);
        if let Some(rest) = rest {
            return self.starred(target, rest, value);
        }
        if let Some(line) = self.swapped(target, value) {
            return vec![line];
        }
        if let Some(pairs) = one_by_one(target, value) {
            let lines = pairs.into_iter().map(|(name, value)| self.assign(&name, None, value));
            return lines.collect();
        }

        self.check_lengths(target, value);
        let value = self.value(value);
        self.parts_into(target, value)
    }

    /// Diagnose literal lists with a different number of items before checking the elements.
    fn check_lengths(&mut self, target: &tree::Expr, value: &tree::Expr) {
        let Written::Tuple(names) = &target.kind else { return };
        let values = match &value.kind {
            Written::List(items) if items.len() != names.len() => {
                let count = match items.len() {
                    1 => "is 1 item".to_owned(),
                    n => format!("are {n} items"),
                };

                let message = format!("there {count} for {} names", names.len());
                return self.wrong(Kind::Type, value.span, message);
            }
            Written::List(items) | Written::Tuple(items) => items,
            _ => return,
        };

        for (name, item) in names.iter().zip(values) {
            self.check_lengths(name, item);
        }
    }

    /// Assigns the parts of a tuple or list to new names and existing places.
    pub(super) fn parts_into(&mut self, target: &tree::Expr, value: Expr) -> Vec<StmtKind> {
        let nodes = self.nodes(&value);
        let mut waiting = Waiting::new();
        let slot = self.slot(target, &value.ty.clone(), &nodes, &mut waiting);
        let mut lines = vec![StmtKind::Unpack { slot, value }];

        // The places that were there before get their parts now, from the left to the right.
        for (place, part) in waiting {
            lines.extend(self.put_part(place, part));
        }
        lines
    }

    /// Checks that no name gets two parts.
    fn are_different(&mut self, target: &tree::Expr) {
        let mut names = HashSet::new();
        for one in target.leaves() {
            if let Written::Name(text) = &one.kind {
                if text != "_" && !names.insert(text) {
                    self.wrong(Kind::Name, one.span, format!("there are two names `{text}`"));
                }
            }
        }
    }

    /// The variables for the parts of a value of type `ty`, which may be these objects.
    fn slot<'a>(
        &mut self,
        target: &'a tree::Expr,
        ty: &Type,
        nodes: &Nodes,
        waiting: &mut Waiting<'a>,
    ) -> Slot {
        if let Written::Tuple(targets) = &target.kind {
            let parts = self.parts_for(targets.len(), ty, target.span);

            let list = matches!(ty, Type::List(_));
            let slots = targets.iter().zip(parts).enumerate().map(|(at, (target, ty))| {
                let step = if list { Step::Item } else { Step::Field(at.to_string()) };
                let nodes = self.state.heap.step(nodes, &step);
                self.slot(target, &ty, &nodes, waiting)
            });
            return if list {
                Slot::List(slots.collect(), target.span)
            } else {
                Slot::Several(slots.collect())
            };
        }

        // A name that is new has its part right away.
        if let Written::Name(text) = &target.kind {
            let name = tree::Name { text: text.clone(), span: target.span };
            self.is_not_const(&name);

            if !self.names.contains_key(text) {
                let var = self.variable(text, ty.clone(), Role::Local, name.span);
                self.state.heap.vars[var].clone_from(nodes);
                self.name_var(&name, var);
                return Slot::One(var);
            }
        }

        let name = match &target.kind {
            Written::Name(text) => text.as_str(),
            Written::Attribute { name, .. } => name.text.as_str(),
            _ => "part",
        };
        let var = self.variable(name, ty.clone(), Role::Waiting, target.span);
        self.state.heap.vars[var].clone_from(nodes);
        waiting.push((target, self.local(var, target.span)));
        Slot::One(var)
    }

    /// The types of `count` parts of a value. When it has another number of them, that is said.
    pub fn parts_for(&mut self, count: usize, ty: &Type, span: Span) -> Vec<Type> {
        let message = match ty {
            Type::List(item) => return vec![(**item).clone(); count],
            Type::Tuple(parts) if parts.len() == count => return parts.clone(),
            Type::Broken => return vec![Type::Broken; count],
            Type::Tuple(parts) => {
                format!("there are {count} names, and the tuple holds {} values", parts.len())
            }
            ty => format!("there are {count} names, and the value is one {ty}"),
        };

        self.wrong(Kind::Type, span, message);
        vec![Type::Broken; count]
    }

    /// Gives a place its part, which waited in a variable.
    fn put_part(&mut self, place: &tree::Expr, part: Expr) -> Vec<StmtKind> {
        if let Written::Name(text) = &place.kind {
            let name = tree::Name { text: text.clone(), span: place.span };
            return vec![self.assign_made(&name, part)];
        }

        let target = self.value_to_change(place);
        if target.ty == Type::Broken || part.ty == Type::Broken {
            return vec![];
        }

        let given = part.ty.clone();
        let part = fitted(part, &target.ty);
        if !target.ty.takes(&part.ty) {
            let message = format!("`{}` is {}, and this is {given}", write_value(place), target.ty);
            self.wrong(Kind::Type, place.span, message);
        }
        self.put_into(target, part, place, false)
    }

    /// `xs[i], xs[j] = xs[j], xs[i]`, where two items of a list change places.
    fn swapped(&mut self, target: &tree::Expr, value: &tree::Expr) -> Option<StmtKind> {
        let (Written::Tuple(targets), Written::Tuple(values)) = (&target.kind, &value.kind) else {
            return None;
        };
        let ([first, second], [right, left]) = (targets.as_slice(), values.as_slice()) else {
            return None;
        };
        let is_same = |one: &tree::Expr, other: &tree::Expr| write_value(one) == write_value(other);
        if !is_same(first, left) || !is_same(second, right) {
            return None;
        }

        let (Written::Index { of, at }, Written::Index { of: other, at: to }) =
            (&first.kind, &second.kind)
        else {
            return None;
        };
        if !is_same(of, other) {
            return None;
        }

        // Only a list has places that can be told by a number.
        let found = self.found.len();
        let list = self.value(of);
        if !matches!(list.ty, Type::List(_)) || !list.is_place() {
            self.found.truncate(found);
            return None;
        }

        let (at, to) = (self.place(at), self.place(to));
        self.change(&list, Change::Itself, &write_value(of), of.span);
        self.replaced(&list, false);
        Some(StmtKind::Swap { of: list, first: at, second: to })
    }
}

/// Each name with its value, when all of them can get theirs one after the other.
fn one_by_one<'a>(
    target: &tree::Expr,
    value: &'a tree::Expr,
) -> Option<Vec<(tree::Name, &'a tree::Expr)>> {
    let (Written::Tuple(targets), Written::Tuple(values)) = (&target.kind, &value.kind) else {
        return None;
    };
    if targets.len() != values.len() {
        return None;
    }

    let names = targets.iter().map(|one| match &one.kind {
        Written::Name(text) => Some(tree::Name { text: text.clone(), span: one.span }),
        _ => None,
    });
    let names: Vec<tree::Name> = names.collect::<Option<_>>()?;

    // No value looks at a name that has its new one by then.
    let mut is_seen = false;
    value.walk(&mut |one| {
        if let Written::Name(text) = &one.kind {
            is_seen |= names.iter().any(|name| name.text == *text);
        }
    });
    (!is_seen).then(|| names.into_iter().zip(values).collect())
}
