//! One thing that a call gets twice, where it is lent for one of them and changes for the other.

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::calls::Summary;
use crate::homes::lent::saying::said;
use crate::homes::reach::{is_object, Reach};
use crate::homes::Summaries;
use crate::source::Span;
use crate::steps::{Body, Does, Line, Link, Make, Slot, Step};
use crate::types::Type;

/// How a thing is reached: from a slot, by these links.
type Way<'a> = (Slot, Vec<&'a Link>);

/// The calls of one function, with what is known about the others.
struct Calls<'a> {
    body: &'a Body,
    reach: &'a Reach,
    /// For each slot, every step that gives it a value.
    fills: Vec<Vec<&'a Step>>,
}

/// Every call that would stop because of what it is given. One that only may stop is none of them.
pub fn twice(body: &Body, reach: &Reach, summaries: &Summaries) -> Vec<Diagnostic> {
    let mut calls = Calls { body, reach, fills: vec![Vec::new(); body.slots.len()] };
    let mut all = Vec::new();
    calls.collect(&body.lines, &mut all);

    let found = all.into_iter().filter_map(|(line, does, args)| {
        let summary = summaries.get(&does.name()?)?;
        calls.wrong(line.span, does, args, summary)
    });
    found.collect()
}

impl<'a> Calls<'a> {
    /// The calls of functions of the program in these lines, and what gives each slot its value.
    fn collect(&mut self, lines: &'a [Line], calls: &mut Vec<(&'a Line, &'a Does, &'a [Slot])>) {
        for line in lines {
            match &line.step {
                Step::Name { into, .. } | Step::Make { into, .. } => {
                    self.fills[*into].push(&line.step);
                }
                Step::Put { place, .. } if place.path.is_empty() => {
                    self.fills[place.root].push(&line.step);
                }

                Step::Call { into, does, args } | Step::Try { into, does, args, .. } => {
                    into.iter().for_each(|into| self.fills[*into].push(&line.step));
                    calls.push((line, does, args));
                }
                _ => {}
            }
            line.step.below().into_iter().for_each(|below| self.collect(below, calls));
        }
    }

    /// The first two arguments that cannot go into one call.
    fn wrong(
        &self,
        span: Span,
        does: &Does,
        args: &[Slot],
        summary: &Summary,
    ) -> Option<Diagnostic> {
        let pairs = (0..args.len()).flat_map(|at| (0..args.len()).map(move |other| (at, other)));
        let mut pairs = pairs.filter(|(at, other)| at != other);
        let (at, other) = pairs.find(|&pair| self.meet(does, args, summary, pair))?;

        let name = |at: usize| summary.names.get(at).cloned().unwrap_or_default();
        let (text, _) = said(self.body, args[other]).unwrap_or_else(|| ("...".to_owned(), None));
        let is_same = self.way(args[at]).1.len() == self.way(args[other]).1.len();

        let message = match is_same {
            true => format!(
                "`{}` and `{}` are both `{text}` here, which changes while it is lent",
                name(at),
                name(other)
            ),
            false => {
                format!("`{}` is `{text}` here, which changes through `{}`", name(other), name(at))
            }
        };

        let written = |at: usize| {
            let word = if does.changes().contains(&at) { "mutable " } else { "" };
            format!("{word}{}: {}", name(at), self.body.slots[args[at]].ty)
        };
        let lent =
            [at, other].into_iter().filter(|at| does.views().contains(at) && name(*at) != "self");
        let lent = lent.map(written).collect::<Vec<_>>().join(", ");

        let wrong = Diagnostic::new(Kind::Type, span, message);
        let wrong = wrong.or("take it without `view`", lent);

        // A change of a copy would be lost.
        Some(match does.changes().contains(&other) || text == "..." {
            true => wrong,
            false => wrong.or("give a copy", format!("clone({text})")),
        })
    }

    /// Whether the argument at `at` changes what the one at `other` has for as long as the call runs.
    fn meet(
        &self,
        does: &Does,
        args: &[Slot],
        summary: &Summary,
        (at, other): (usize, usize),
    ) -> bool {
        let ty = &self.body.slots[args[other]].ty;
        let is_lent = |at: &usize| does.views().contains(at);
        if !does.changes().contains(&at) || !is_object(ty) || !is_lent(&at) && !is_lent(&other) {
            return false;
        }

        let ((root, way), (other_root, other_way)) = (self.way(args[at]), self.way(args[other]));
        let is_there = root == other_root
            && way.len() <= other_way.len()
            && way.iter().zip(&other_way).all(|(one, other)| self.is_same(one, other));
        if !is_there {
            return false;
        }

        let changes = summary.changes.get(&at).is_some_and(|all| all.contains(ty.bare()));
        match way.len() == other_way.len() {
            true => is_lent(&at) || changes,
            // Another thing of the same type may be the one that changes.
            false => {
                let of = &self.body.slots[args[at]].ty;
                is_lent(&other) && changes && self.reach.places(of, ty.bare()) == 1
            }
        }
    }

    /// Where a slot has its thing from. By the time of the call, a name of the program may stand for what was
    /// at a place before, and for what another name meant before.
    fn way(&self, slot: Slot) -> Way<'a> {
        let [Step::Name { place, .. }] = self.fills[slot].as_slice() else {
            return (slot, Vec::new());
        };
        let (root, mut way) = self.way(place.root);
        way.extend(place.path.iter().filter(|link| !matches!(link, Link::Known)));

        let begins = usize::from(self.body.slots[root].given.is_none());
        let is_fixed = way.is_empty() && self.fills[root].len() <= begins;
        match self.body.slots[slot].name.is_none() || is_fixed {
            true => (root, way),
            false => (slot, Vec::new()),
        }
    }

    /// Whether two links surely lead to the same thing.
    fn is_same(&self, one: &Link, other: &Link) -> bool {
        match (one, other) {
            (Link::Field(one), Link::Field(other)) => one == other,
            (Link::Part(one), Link::Part(other)) => one == other,
            (Link::Item(one), Link::Item(other)) | (Link::Key(one), Link::Key(other)) => {
                let ((root, way), (other_root, other_way)) = (self.way(*one), self.way(*other));
                let is_one = root == other_root && way.len() == other_way.len();
                is_one && way.iter().zip(&other_way).all(|(one, other)| self.is_same(one, other))
                    || self.is_same_literal(*one, *other)
            }
            _ => false,
        }
    }

    /// Whether the program writes the same number or text for both.
    fn is_same_literal(&self, one: Slot, other: Slot) -> bool {
        let made = |slot: Slot| match self.fills[slot].as_slice() {
            [Step::Make { what, .. }] => Some(what),
            _ => None,
        };
        match (made(one), made(other)) {
            (Some(Make::Int(one)), Some(Make::Int(other))) => one == other,
            (Some(Make::Text(one)), Some(Make::Text(other))) => one == other,
            _ => false,
        }
    }
}

impl Reach {
    /// In how many places of a value something of a type can be. What stands in a list may be in many.
    fn places(&self, of: &Type, wanted: &Type) -> usize {
        let mut open = vec![of.bare().held().clone()];
        let mut seen: Vec<Type> = Vec::new();
        let mut count = 0;

        while let Some(ty) = open.pop() {
            let is_one = matches!(ty, Type::Class(..) | Type::Tuple(_) | Type::Maybe(_));
            if seen.contains(&ty) || !is_one {
                count += if self.holds(&ty, wanted) { 2 } else { 0 };
                continue;
            }

            for inner in self.inside(&ty) {
                let inner = inner.bare().held().clone();
                match inner == *wanted {
                    true => count += 1,
                    false => open.push(inner),
                }
            }
            seen.push(ty);
        }
        count
    }
}
