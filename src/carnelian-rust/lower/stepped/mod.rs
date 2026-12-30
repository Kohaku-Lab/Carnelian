//! Steps to Rust, in the plainest way: a line for each step, and a variable for each value that is kept.
//!
//! - `slots`: which slots are the same variable, and where each begins
//! - `lines`: steps that have lines of their own, and the ways out of them
//! - `failing`: errors, and how they come to an `except`
//! - `opening`: values that are taken apart
//! - `places`: names for what is there, and new values for it
//! - `pointers`: variables that several share an object by
//! - `repeats`: variables that get a value again
//! - `calls`: what a call does, written as the value that it stands for

mod calls;
mod closures;
mod failing;
mod lines;
mod opening;
mod places;
mod pointers;
mod repeats;
mod slots;

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Stmt, StmtKind};
use crate::lower::names::{name, own_name};
use crate::lower::plan::Plan;
use crate::lower::stepped::lines::Frame;
use crate::lower::stepped::slots::Slots;
use crate::lower::types::owned;
use crate::lower::values::Rep;
use crate::program::{self, ExprKind, Function, Role, Variable};
use crate::source::Span;
use crate::steps::{Body, Kind, Slot};
use crate::types::Type;

pub use pointers::{is_shared, shared};

/// The steps of a function while they become Rust.
pub struct Stepped<'s, 'l> {
    low: &'s mut Lowerer<'l>,
    body: &'s Body,
    slots: Slots,
    /// The loops, scopes and `try` around the line at hand, from the outside in.
    frames: Vec<Frame<'s>>,

    /// The labels that something goes to.
    labels: BTreeSet<String>,
    /// For each walk through a file, the slot of the file.
    files: HashMap<Slot, Slot>,
    /// The type of each error that may be one of several.
    sets: HashMap<Slot, String>,
    span: Span,
}

impl Lowerer<'_> {
    /// The lines of a function, made from its steps.
    pub fn stepped(&mut self, function: &Function) -> Vec<Stmt> {
        let body = match crate::steps::steps(function) {
            Ok(body) => body,
            Err(missing) => {
                let what = missing.iter().map(|one| one.what).collect::<Vec<_>>().join(", ");
                return vec![Stmt { kind: StmtKind::Last(no_rust(&what)), span: function.span }];
            }
        };

        let slots = Slots::new(&body);
        self.knows_slots(function, &body, &slots);
        let mut stepped = Stepped {
            low: self,
            body: &body,
            slots,
            frames: Vec::new(),
            labels: BTreeSet::new(),
            files: HashMap::new(),
            sets: HashMap::new(),
            span: function.span,
        };

        let mut lines = stepped.lines(&body.lines);
        if !lines::ends(&body.lines) && self.raises.is_some() {
            let kind = StmtKind::Return(Some(self.well(Expr::Unit)));
            lines.push(Stmt { kind, span: function.span });
        }
        lines
    }

    /// Lets every slot be a variable with a name that no other one has.
    fn knows_slots(&mut self, function: &Function, body: &Body, slots: &Slots) {
        let given: Vec<Option<String>> = (0..body.slots.len())
            .map(|slot| body.slots[slot].given.map(|_| self.plan.rust(slot)))
            .collect();

        let vars =
            body.slots.iter().enumerate().map(|(slot, kept)| match function.vars.get(slot) {
                Some(var) => Variable { changes: slots.changes(slot), ..var.clone() },
                None => Variable::new(&format!("t{slot}"), kept.ty.clone(), Role::Local, 0),
            });
        let vars: Vec<Variable> = vars.collect();

        self.reps = body.slots.iter().map(rep).collect();
        self.types = vars.iter().map(|var| var.ty.clone()).collect();
        let empty = Function { vars, body: Vec::new(), ..function.clone() };
        self.plan = Plan::new(&empty, &self.consts);
        self.plan.shared =
            (0..body.slots.len()).filter(|slot| is_shared(&body.slots[*slot].ty)).collect();

        let mut taken: HashSet<String> = self.consts.iter().cloned().collect();
        taken.extend(given.iter().flatten().cloned());
        taken.extend(calls::functions(&body.lines).into_iter().map(name));

        for (slot, given) in given.into_iter().enumerate() {
            let rust = given.unwrap_or_else(|| {
                let own = own_name(&empty.vars[slot].name);
                let own = if slots.is_used(slots.of(slot)) { own } else { format!("_{own}") };
                let mut names = std::iter::once(own.clone())
                    .chain((2..).map(|number| format!("{own}_{number}")));
                names.find(|one| !taken.contains(one)).unwrap_or_default()
            });

            if slots.of(slot) == slot {
                taken.insert(rust.clone());
            }
            self.plan.rename(slot, rust);
        }
    }
}

/// How a slot is held.
fn rep(kept: &crate::steps::Kept) -> Rep {
    match (kept.given, &kept.ty) {
        (_, ty) if ty.is_plain() => Rep::Plain,
        (_, ty) if is_shared(ty) => Rep::Place,
        (None, _) => Rep::Place,
        (Some(_), Type::Str | Type::Bytes | Type::Any(..)) => Rep::Slice,
        (Some(_), _) => Rep::Ref,
    }
}

/// Stands where a step has no Rust yet.
fn no_rust(what: &str) -> Expr {
    Expr::Name(format!("todo!(\"no Rust yet for {}\")", what.replace(['"', '\\', '{', '}'], "")))
}

impl Stepped<'_, '_> {
    /// A slot as a value of the program.
    fn local(&self, slot: Slot) -> program::Expr {
        let ty = self.body.slots[slot].ty.clone();
        program::Expr { kind: ExprKind::Local(self.slots.of(slot)), ty, span: self.span }
    }

    /// Several of them.
    fn locals(&self, slots: &[Slot]) -> Vec<program::Expr> {
        slots.iter().map(|slot| self.local(*slot)).collect()
    }

    /// The name of a slot in Rust.
    fn name(&self, slot: Slot) -> String {
        self.low.plan.rust(self.slots.of(slot))
    }

    /// What is in a slot, for somebody who keeps it. An error is only there once.
    fn kept(&mut self, slot: Slot) -> Expr {
        let is_error = matches!(self.body.slots[slot].kind, Kind::Error(_))
            || self.body.slots[slot].ty.key().is_some_and(|name| self.low.errors.contains(name));
        match is_error && self.body.slots[self.slots.of(slot)].given.is_none() {
            true => Expr::Name(self.name(slot)),
            false => {
                let local = self.local(slot);
                self.low.owned(&local)
            }
        }
    }

    /// The line that gives a slot its first value.
    fn first(&mut self, into: Slot, value: Expr, says_type: bool) -> StmtKind {
        let slot = self.slots.of(into);
        let name = self.name(into);
        if !self.slots.begins_here(slot) {
            return StmtKind::Assign { place: Expr::Name(name), value };
        }

        let ty = says_type.then(|| owned(&self.body.slots[into].ty));
        StmtKind::Let { mutable: self.slots.changes(slot), name, ty, value: Some(value) }
    }
}
