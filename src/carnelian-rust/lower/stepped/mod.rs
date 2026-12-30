//! Steps to Rust, in the plainest way: a line for each step, and a variable for each value that is kept.
//!
//! - `flow`: where the lines go, and where the variables begin
//! - `objects`: things, and what they are known by
//! - `calls`: what a call does, written as the value that it stands for

mod calls;
mod flow;
mod objects;

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::lower::declarations::Lowerer;
use crate::lower::names::{name, own_name, unused_name};
use crate::lower::plan::Plan;
use crate::lower::stepped::flow::{Frame, Slots};
use crate::lower::types::owned;
use crate::lower::values::Rep;
use crate::program::{self, ExprKind, Function, Mode, Role, Variable};
use crate::source::Span;
use crate::steps::{Body, Kind, Slot};
use crate::types::Type;

pub use objects::{is_pointed, is_shared, shared, shared_as};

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
    missing: Option<(String, Span)>,
    span: Span,
}

impl Lowerer<'_> {
    /// The lines of a function, made from its steps.
    pub fn stepped(&mut self, function: &Function) -> Vec<Stmt> {
        let mut helpers = std::mem::take(&mut self.helpers);
        let mut uses = std::mem::take(&mut self.uses);
        let mut shown = std::mem::take(&mut self.shown.types);
        let mut distinct = std::mem::take(&mut self.shown.distinct);
        let result = self.try_steps(function);

        std::mem::swap(&mut helpers, &mut self.helpers);
        std::mem::swap(&mut uses, &mut self.uses);
        std::mem::swap(&mut shown, &mut self.shown.types);
        std::mem::swap(&mut distinct, &mut self.shown.distinct);
        if result.is_ok() {
            helpers.into_iter().for_each(|one| self.needs(one));
            self.uses.extend(uses);
            self.shown.types.extend(shown);
            self.shown.distinct.extend(distinct);
        }

        result.unwrap_or_else(|(what, span)| {
            self.plan = Plan::new(function, &self.consts);
            let mut lines = Vec::new();
            let params = function
                .vars
                .iter()
                .enumerate()
                .filter(|(_, var)| matches!(var.role, Role::Param(_)));

            for (at, _) in params.take(function.params.len()) {
                if self.plan.is_used(at) {
                    let name = self.plan.rust(at);
                    let kind = StmtKind::Rust(format!("let _ = &{name};"));
                    lines.push(Stmt { kind, span });
                }
            }

            lines.push(Stmt { kind: StmtKind::Last(no_rust(&what)), span });
            lines
        })
    }

    /// The Rust body, or the first step that prevents making one.
    fn try_steps(&mut self, function: &Function) -> Result<Vec<Stmt>, (String, Span)> {
        let body = match crate::steps::steps(function) {
            Ok(body) => body,
            Err(missing) => {
                let first = missing.first().expect("a missing step has a reason");
                return Err((first.what.to_owned(), first.span));
            }
        };

        let slots = Slots::new(&body);
        self.knows_slots(function, &body, &slots);
        let mut lines = Vec::new();
        for slot in self.derefs.drain() {
            if slots.is_used(slot) {
                let name = self.plan.rust(slot);
                let value = Some(Expr::name("self").deref());
                let kind = StmtKind::Let { mutable: false, name, ty: None, value };
                lines.push(Stmt { kind, span: function.span });
            }
        }

        let mut stepped = Stepped {
            low: self,
            body: &body,
            slots,

            frames: Vec::new(),
            labels: BTreeSet::new(),
            files: HashMap::new(),
            sets: HashMap::new(),
            missing: None,
            span: function.span,
        };

        lines.extend(stepped.lines(&body.lines));
        if let Some(missing) = stepped.missing {
            return Err(missing);
        }
        if !flow::ends(&body.lines) && self.raises.is_some() {
            let kind = StmtKind::Return(Some(self.well(Expr::Unit)));
            lines.push(Stmt { kind, span: function.span });
        }
        Ok(lines)
    }

    /// Notes that a function looks at things where they stand, if it does.
    fn uses_places(&mut self, body: &Body) {
        let stands = |kept: &crate::steps::Kept| {
            is_place(kept) || kept.ty.has_own_parts() || self.has_own_fields(&kept.ty)
        };
        if body.slots.iter().any(stands) {
            self.uses.insert("carnelian_std::own::At".to_owned());
        }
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
            (0..body.slots.len()).filter(|slot| is_pointer(&body.slots[*slot])).collect();

        self.plan.own = (0..body.slots.len()).filter(|slot| body.slots[*slot].is_own).collect();
        self.plan.parts =
            (0..body.slots.len()).filter(|slot| is_place(&body.slots[*slot])).collect();
        self.uses_places(body);

        let mut taken: HashSet<String> = self.consts.iter().cloned().collect();
        taken.extend(given.iter().flatten().cloned());
        taken.extend(calls::functions(&body.lines).into_iter().map(name));

        for (slot, given) in given.into_iter().enumerate() {
            let receiver = self.derefs.contains(&slot);
            let rust = given.filter(|_| !receiver).unwrap_or_else(|| {
                let own =
                    if receiver { "this".to_owned() } else { own_name(&empty.vars[slot].name) };
                let one = slots.of(slot);
                let own = match slots.is_used(one) && !slots.is_replaced(one) {
                    true => own,
                    false => unused_name(&own),
                };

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

/// Whether a slot is a pointer that Rust does not hide behind a name.
fn is_pointer(kept: &crate::steps::Kept) -> bool {
    is_shared(&kept.ty) && !kept.is_view && !kept.is_own
}

/// Whether a slot is a name for something without a pointer to it, or a place that somebody lends.
fn is_place(kept: &crate::steps::Kept) -> bool {
    kept.is_part || kept.is_lent
}

/// How a slot is held.
fn rep(kept: &crate::steps::Kept) -> Rep {
    match (kept.given, &kept.ty) {
        (_, ty) if ty.is_plain() => Rep::Plain,
        _ if kept.is_own => Rep::Place,
        (Some(Mode::Mutable), _) if kept.is_view => Rep::MutRef,
        (Some(_), Type::List(_)) if kept.is_view => Rep::Slice,

        (Some(_), _) if kept.is_view => Rep::Ref,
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
    /// The first step without Rust replaces the whole function body.
    fn no_rust(&mut self, what: &str) -> Expr {
        self.missing.get_or_insert_with(|| (what.to_owned(), self.span));
        Expr::Unit
    }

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

    /// Whether a slot is only lent for as long as the function runs.
    fn is_view(&self, slot: Slot) -> bool {
        self.body.slots[self.slots.of(slot)].is_view
    }

    /// Whether a slot has a thing itself, and no pointer to it.
    fn is_own(&self, slot: Slot) -> bool {
        self.body.slots[self.slots.of(slot)].is_own
    }

    /// What is in a slot, for somebody who keeps it. An error is only there once.
    fn kept(&mut self, slot: Slot) -> Expr {
        if self.is_own(slot) {
            return Expr::Name(self.name(slot));
        }

        let is_error = matches!(self.body.slots[slot].kind, Kind::Error(_))
            || self.body.slots[slot].ty.key().is_some_and(|name| self.low.is_error(name));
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
