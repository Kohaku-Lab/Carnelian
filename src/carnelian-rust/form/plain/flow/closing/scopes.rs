//! A scope body, its single cleanup, and the continuation selected by that body.

use crate::form::plain::flow::closing::{Exits, Route};
use crate::form::plain::flow::Frame;
use crate::form::plain::Plain;
use crate::form::questions::quiet;
use crate::form::rust::{Arm, Expr, Stmt, StmtKind};
use crate::steps::{ends, Kind, Line};

impl<'a> Plain<'a> {
    /// A labelled expression whose result describes the way out of this scope.
    pub(in crate::form::plain::flow) fn shared_close(
        &mut self,
        way: usize,
        body: &'a [Line],
        closes: &'a [Line],
    ) -> Option<Vec<Stmt>> {
        if closes.is_empty() || !Exits::shared(body, self.jobs.cooperative && !self.jobs.shielded) {
            return None;
        }
        let span = self.span;
        if let Some(lines) = self.result_scope(way, body, closes) {
            self.span = span;
            return Some(lines);
        }

        let carried = self.begins.before(self.number).to_vec();
        let left = self.names.fresh("left");
        self.frames.push(Frame::Way(way));
        self.frames.push(Frame::Joining(Exits::new(way, body, left.clone())));
        let mut body = self.in_block(body, false);
        let Some(Frame::Joining(mut exits)) = self.frames.pop() else { return None };
        self.frames.pop();
        self.span = span;

        if exits.routes.is_empty() {
            if exits.through {
                body.extend(self.normal_close(closes));
            }
            return Some(body);
        }

        let carry = exits.through && !carried.is_empty();
        let mut lines = self.keep_resources(&mut body);
        if !exits.shorten(&mut body, carry) {
            lines.push(self.at_hand(exits.declaration(carry)));
        }
        let end = exits.through.then(|| {
            if exits.flag() {
                return Box::new(Expr::Bool(true));
            }
            if exits.optional() {
                return Box::new(Expr::name("None"));
            }
            let next =
                if carry { Expr::name(&self.continued(&carried, false)) } else { Expr::Unit };
            Box::new(Expr::call(&exits.path(exits.routes.len()), next))
        });

        let value = Expr::Labelled { label: exits.label.clone(), body, end };
        lines.push(self.at_hand(StmtKind::Let {
            mutable: false,
            name: left,
            ty: None,
            value: Some(value),
        }));
        lines.extend(self.close(&exits, closes));
        self.span = span;

        if !ends(closes) {
            let kind = self.resume(&exits, &carried);
            lines.push(self.at_hand(kind));
        }
        Some(lines)
    }

    /// Takes the names out of a body whose end can be noticed, to declare them before it.
    pub(super) fn keep_resources(&self, lines: &mut [Stmt]) -> Vec<Stmt> {
        let mut outside = vec![];
        for line in lines {
            let StmtKind::Let { name, mutable, ty, value } = &mut line.kind else { continue };
            let Some((_, slot)) = self.body.slots.iter().enumerate().find(|(i, slot)| {
                slot.name.is_some() && self.names.of(*i) == name && slot.kind == Kind::Value
            }) else {
                continue;
            };
            if quiet(self.program, &slot.ty) {
                continue;
            }

            let Some(value) = value.take() else { continue };
            let kind = StmtKind::Let {
                name: name.clone(),
                mutable: *mutable,
                ty: ty.clone(),
                value: None,
            };
            outside.push(Stmt { kind, span: line.span });
            line.kind = StmtKind::Assign { place: Expr::name(name), value };
        }
        outside
    }

    /// The normal completion of a body with no other way out.
    pub(in crate::form::plain::flow) fn normal_close(&mut self, closes: &'a [Line]) -> Vec<Stmt> {
        let exits = Exits::new(0, &[], String::new());
        self.close(&exits, closes)
    }

    /// A scope with one way out: its value, the closing lines, and the leaving.
    pub(in crate::form::plain::flow) fn single_close(
        &mut self,
        route: &Route,
        value: Option<Expr>,
        closes: &'a [Line],
    ) -> Vec<Stmt> {
        let mut lines = Vec::new();
        let name = self.names.fresh("given");
        let value = value.map(|value| {
            let kind =
                StmtKind::Let { mutable: false, name: name.clone(), ty: None, value: Some(value) };
            lines.push(self.at_hand(kind));
            Expr::name(&name)
        });

        self.finish_reads(&mut lines, self.number, false);
        let mut exits = Exits::new(0, &[], name);
        exits.direct = true;
        exits.through = false;
        exits.routes.push(route.clone());
        lines.extend(self.close(&exits, closes));
        if !ends(closes) {
            lines.extend(self.deliver(route.to, route.slot, value, route.known.as_deref()));
        }
        lines
    }

    /// The closing lines, where a cancellation of the group does not reach.
    fn close(&mut self, exits: &Exits, closes: &'a [Line]) -> Vec<Stmt> {
        let was = std::mem::replace(&mut self.jobs.shielded, true);
        self.frames.push(Frame::Closing(exits.clone()));
        let lines = self.in_block(closes, false);
        self.frames.pop();
        self.jobs.shielded = was;
        lines
    }

    /// The continuation for each possible destination of this block.
    fn resume(&mut self, exits: &Exits, carried: &[usize]) -> StmtKind {
        if exits.optional() {
            let route = &exits.routes[0];
            let name = self.names.fresh("value");
            let condition = if exits.flag() {
                Expr::Not(Box::new(Expr::name(&exits.left)))
            } else {
                Expr::Written(vec![
                    Ok(format!("let Some({name}) = ")),
                    Err(Expr::name(&exits.left)),
                ])
            };

            let value = route.slot.map(|_| Expr::name(&name));
            let body = self.deliver(route.to, route.slot, value, route.known.as_deref());
            return StmtKind::If { condition, body, otherwise: vec![] };
        }

        let mut arms = Vec::new();
        for (i, route) in exits.routes.iter().enumerate() {
            let name = if route.slot.is_some() { self.names.fresh("value") } else { "_".into() };
            let pattern = format!("{}({name})", exits.path(i));
            let value = route.slot.map(|_| Expr::name(&name));
            let body = self.deliver(route.to, route.slot, value, route.known.as_deref());
            arms.push(Arm { pattern, guard: None, body });
        }

        let mut takes = None;
        if exits.through {
            let name = if carried.is_empty() { "_" } else { "kept" };
            let pattern = format!("{}({name})", exits.path(arms.len()));
            let mut body = vec![];
            if !carried.is_empty() {
                takes = Some(format!("let {} = ", self.continued(carried, true)));
                body = self.last(Expr::name(name));
            }
            arms.push(Arm { pattern, guard: None, body });
        }

        StmtKind::Match { takes, subject: Expr::name(&exits.left), arms, at: None }
    }

    /// Names initialized only on the path that reaches the following line.
    fn continued(&self, slots: &[usize], bind: bool) -> String {
        let names = slots
            .iter()
            .map(|&slot| {
                let mutable = if bind && self.changing[slot] { "mut " } else { "" };
                format!("{mutable}{}", self.names.of(slot))
            })
            .collect::<Vec<_>>();
        if names.len() == 1 {
            names[0].clone()
        } else {
            format!("({})", names.join(", "))
        }
    }

    /// The ways out of the scope that is being closed.
    fn pending(&self) -> Option<&Exits> {
        self.frames.iter().rev().find_map(|frame| match frame {
            Frame::Closing(exits) => Some(exits),
            _ => None,
        })
    }

    /// Whether this departure was a failure or a cancellation.
    pub(in crate::form::plain) fn exit_failed(&self) -> Expr {
        let Some(exits) = self.pending() else { return Expr::Bool(false) };
        condition(exits, Route::failed)
    }

    /// The concrete error borrowed by the manager, including a failed inner cleanup.
    pub(in crate::form::plain) fn exit_error(&self) -> Expr {
        let Some(exits) = self.pending() else { return Expr::name("None") };
        let mut cases = Vec::new();
        for (at, route) in exits.routes.iter().enumerate() {
            if route.errors.is_empty() {
                continue;
            }
            let value = if exits.direct { format!("&{}", exits.left) } else { "e".into() };
            let error = self.concrete(
                route,
                &value,
                |_, e| format!("{e} as &dyn std::error::Error"),
                false,
            );
            if exits.direct {
                return Expr::name(&format!("Some({error})"));
            }
            cases.push(format!("{}(e) => Some({error})", exits.path(at)));
        }

        if cases.is_empty() {
            return Expr::name("None");
        }
        if exits.through || cases.len() < exits.routes.len() {
            cases.push("_ => None".into());
        }
        Expr::name(&format!("match &{} {{ {} }}", exits.left, cases.join(", ")))
    }
}

/// A test of the departure that does not take its payload.
pub(super) fn condition(exits: &Exits, has: impl Fn(&Route) -> bool) -> Expr {
    if exits.flag() && has(&exits.routes[0]) {
        return Expr::Not(Box::new(Expr::name(&exits.left)));
    }
    let mut cases = Vec::new();
    for (i, route) in exits.routes.iter().enumerate() {
        if has(route) {
            cases.push(format!("{}(_)", exits.path(i)));
        }
    }
    if cases.is_empty() {
        return Expr::Bool(false);
    }
    if cases.len() == exits.routes.len() && !exits.through {
        return Expr::Bool(true);
    }
    Expr::name(&format!("matches!(&{}, {})", exits.left, cases.join(" | ")))
}
