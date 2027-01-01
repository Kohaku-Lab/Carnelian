//! `a, b = value`.

use std::collections::HashSet;

use crate::check::checker::Checker;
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
        if let Some(lines) = self.swapped(target, value) {
            return lines;
        }
        if let Some(pairs) = named_parts(target, value) {
            return self.give_names(pairs);
        }

        self.check_lengths(target, value);
        let value = self.value(value);
        self.parts_into(target, value)
    }

    /// Separate inputs keep their own expected types and may name borrowed parts directly.
    /// Fresh block locals have no earlier observers, even on an exceptional exit.
    fn give_names(&mut self, pairs: Vec<(tree::Name, &tree::Expr)>) -> Vec<StmtKind> {
        // A name carried around a loop or declared for a join already has a binding.
        // Earlier closures cannot capture new slots; named_parts excludes reads in the inputs.
        let fresh = pairs.iter().all(|(name, _)| !self.names.contains_key(&name.text));
        let mut writes: Vec<_> =
            pairs.into_iter().map(|(name, v)| self.assign(&name, None, v)).collect();
        if fresh && writes.iter().all(|s| matches!(s, StmtKind::Set { is_first: true, .. })) {
            return writes;
        }

        let last = writes.iter().rposition(|line| match line {
            StmtKind::Set { value, .. } => value.may_act_or_stop(),
            _ => true,
        });
        let Some(last) = last.filter(|i| *i > 0) else { return writes };

        let mut reads = Vec::new();
        for line in &mut writes[..=last] {
            if let StmtKind::Set { value, .. } = line {
                *value = self.item_input("part", value.clone(), &mut reads);
            } else if matches!(line, StmtKind::Value(_)) {
                reads.push(std::mem::replace(line, StmtKind::Pass));
            }
        }
        reads.extend(writes);
        reads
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
        let mut waiting = Waiting::new();
        let slot = self.slot(target, &value.ty.clone(), &mut waiting);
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

    /// The variables for the parts of a value of type `ty`.
    fn slot<'a>(&mut self, target: &'a tree::Expr, ty: &Type, waiting: &mut Waiting<'a>) -> Slot {
        if let Written::Tuple(targets) = &target.kind {
            let parts = self.parts_for(targets.len(), ty, target.span);

            let list = matches!(ty, Type::List(_));
            let slots = targets.iter().zip(parts);
            let slots = slots.map(|(target, ty)| self.slot(target, &ty, waiting));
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

            if waiting.is_empty() && !self.names.contains_key(text) {
                self.hides(&name, (name.span.start, name.span.end), "other, more = ...");
                let var = self.variable(text, ty.clone(), Role::Local, name.span);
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
        let part = self.fit(part, &target.ty);
        if !target.ty.takes(&part.ty) {
            let message = format!("`{}` is {}, and this is {given}", write_value(place), target.ty);
            self.wrong(Kind::Type, place.span, message);
        }
        self.put_into(target, part, place)
    }
}

/// Independent type contexts for names that no input refers to directly.
fn named_parts<'a>(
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

    let mut seen = false;
    value.walk(&mut |one| {
        if let Written::Name(text) = &one.kind {
            seen |= names.iter().any(|name| name.text == *text);
        }
    });
    (!seen).then(|| names.into_iter().zip(values).collect())
}
