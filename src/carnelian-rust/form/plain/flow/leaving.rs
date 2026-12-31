//! The ways out of a line, past everything that runs on the way.

use crate::form::plain::Plain;
use crate::form::questions::Exits;
use crate::form::rust::{Arm, Expr, Helper, Stmt, StmtKind};
use crate::program::Exit;
use crate::steps::{Kind, Line, Slot, Step, Way};

/// Something around a line that a way out of it passes.
#[derive(Clone, Debug)]
pub enum Frame<'a> {
    /// A loop or a scope with its number.
    Way(usize),
    /// Lines that run on every way out.
    Closes(&'a [Line]),
    /// A `try` with its number.
    Catch(usize),
    /// The destinations that pass one cleanup.
    Joining(Exits),
}

impl<'a> Plain<'a> {
    /// Goes on somewhere else. The value is there before anything runs on the way.
    pub fn leave(&mut self, line: &Line, to: Way, with: Option<Slot>) -> Vec<Stmt> {
        let value = with.map(|slot| {
            let value = self.given(line, 0);
            self.replaces(to, slot, value)
        });
        for frame in self.frames.iter().rev() {
            if let Frame::Joining(exits) = frame {
                if let Some(left) = exits.leave(to, &value) {
                    return vec![self.at_hand(left)];
                }
            }
        }

        let to = match (to, &self.departing) {
            (Way::Failed(exit), Some((Way::Cancelled, _))) if !self.caught_inside(exit) => {
                Way::Cancelled
            }
            _ => to,
        };
        if let Some(label) = with.and_then(|slot| self.joins_failure(to, slot)) {
            let left = Expr::Leave { label, value: value.map(Box::new) };
            return vec![self.at_hand(StmtKind::Value(left))];
        }
        self.leave_with(to, with, value)
    }

    /// Gives a computed value to the destination after crossing the remaining scopes.
    pub(in crate::form::plain) fn leave_with(
        &mut self,
        to: Way,
        with: Option<Slot>,
        value: Option<Expr>,
    ) -> Vec<Stmt> {
        self.deliver(to, with, value, None)
    }

    /// A group has already selected a concrete error before leaving its enclosing scopes.
    pub(in crate::form::plain) fn deliver(
        &mut self,
        to: Way,
        with: Option<Slot>,
        mut value: Option<Expr>,
        known: Option<&str>,
    ) -> Vec<Stmt> {
        let span = self.span;
        let mut lines = Vec::new();

        let passed = self.passed(to);
        if !passed.is_empty() {
            value = value.map(|value| {
                let name = self.names.fresh("given");
                self.temporary.insert(name.clone());
                let held = Some(value);
                let kind =
                    StmtKind::Let { mutable: false, name: name.clone(), ty: None, value: held };
                lines.push(self.at_hand(kind));
                Expr::Name(name)
            });
        }

        let around = self.frames.clone();
        for (at, closes) in passed {
            self.frames.truncate(at);
            let was = std::mem::replace(&mut self.jobs.shielded, true);
            let depth = std::mem::replace(&mut self.closing_at, at);
            let departure = self.departing.take();
            self.departing = Some((to, with.zip(value.clone())));

            let selected = std::mem::replace(&mut self.selected, known.map(str::to_owned));
            let body = self.lines(closes);
            let ends = self.after_close(crate::steps::ends(closes), &mut value, &mut lines, body);
            self.selected = selected;
            self.departing = departure;
            self.closing_at = depth;
            self.jobs.shielded = was;

            if ends {
                self.frames = around;
                return lines;
            }
        }

        self.frames = around;
        self.span = span;
        let goes = self.final_exit(to, with, value, known);
        lines.push(self.at_hand(goes));
        lines
    }

    /// The selected destination after all the intervening scopes have closed.
    fn final_exit(
        &mut self,
        to: Way,
        with: Option<Slot>,
        value: Option<Expr>,
        known: Option<&str>,
    ) -> StmtKind {
        match (to, known, value) {
            (Way::Cancelled, None, Some(value)) if with.is_some() => {
                let slot = with.unwrap_or_default();
                let boxed = self.by_error(slot, "closing", |_, name| {
                    format!("Box::new({name}) as Box<dyn std::error::Error>")
                });
                let store = Expr::Written(vec![
                    Ok("{ let closing = ".into()),
                    Err(value),
                    Ok(format!("; __crn_cleanup.replace(Some({boxed})); None }}")),
                ]);
                StmtKind::Return(Some(store))
            }

            (Way::Failed(exit), Some(error), Some(value)) => self.sends(error, value, exit),
            (_, _, value) => self.goes(to, with, value),
        }
    }

    /// Closes a writer once before dispatching the value and destination from its body.
    pub(super) fn shared_close(
        &mut self,
        way: usize,
        body: &'a [Line],
        closes: &'a [Line],
    ) -> Option<Vec<Stmt>> {
        if closes.iter().any(|line| {
            matches!(
                line.step,
                crate::steps::Step::Try { .. }
                    | crate::steps::Step::Make { what: crate::steps::Make::Failed, .. }
            )
        }) {
            return None;
        }

        let exits = Exits::of(way, body, closes, |slot| self.errors_in(slot))?;
        if !self.begins.before(self.number).is_empty() || !self.can_close_after(body) {
            return None;
        }

        let span = self.span;
        let mut all: Vec<_> =
            exits.declaration().into_iter().map(|kind| self.at_hand(kind)).collect();
        self.frames.push(Frame::Joining(exits.clone()));
        let lines = self.lines(body);
        self.frames.pop();

        let name = self.names.fresh(if exits.through { "failure" } else { "next" });
        let label = exits.label.clone();
        let end = exits.through.then(|| Box::new(Expr::name("None")));
        let value = Expr::Labelled { label, body: lines, end };
        let held =
            StmtKind::Let { mutable: false, name: name.clone(), ty: None, value: Some(value) };
        all.push(Stmt { kind: held, span });
        all.extend(self.lines(closes));
        self.span = span;

        let mut arms = Vec::new();
        for (i, &(to, slot)) in exits.routes.iter().enumerate() {
            let binding = if slot.is_some() { self.names.fresh("value") } else { "_".to_owned() };
            let pattern = format!("{}({binding})", exits.path(i));
            let body = self.leave_with(to, slot, slot.map(|_| Expr::name(&binding)));
            arms.push(Arm { pattern, guard: None, body });
            if exits.through {
                arms.push(Arm { pattern: "None".into(), guard: None, body: Vec::new() });
                break;
            }
        }

        let subject = Expr::Name(name);
        let kind = StmtKind::Match { takes: None, subject, arms, at: None };
        all.push(Stmt { kind, span });
        Some(all)
    }

    /// Keep the cleanup in the body if leaving it could drop a local resource first.
    fn can_close_after(&self, body: &[Line]) -> bool {
        body.iter().all(|line| {
            let made = match &line.step {
                Step::Name { into, .. } | Step::Make { into, .. } => Some(*into),
                Step::Call { into, .. } | Step::Try { into, .. } => *into,
                _ => None,
            };

            if let Some(slot) = made {
                let kept = &self.body.slots[slot];
                if kept.kind != Kind::Walk && !crate::form::questions::quiet(self.program, &kept.ty)
                {
                    return false;
                }
            }
            line.step.below().iter().all(|lines| self.can_close_after(lines))
        })
    }

    /// The lines that a way out passes, from the inside out, with how many frames are around each.
    fn passed(&self, to: Way) -> Vec<(usize, &'a [Line])> {
        if matches!(to, Way::Stop | Way::Never) {
            return Vec::new();
        }
        let is_target = |frame: &Frame<'_>| match (to, frame) {
            (Way::Behind(way) | Way::Again(way), Frame::Way(one)) => way == *one,
            (Way::Failed(Exit::Try(number)), Frame::Catch(one)) => number == *one,
            _ => false,
        };
        let from = self.frames.iter().rposition(is_target).map_or(0, |at| at + 1);

        let inside = self.frames.iter().enumerate().skip(from).rev();
        let closes = inside.filter_map(|(at, frame)| match frame {
            Frame::Closes(closes) if !closes.is_empty() => Some((at, *closes)),
            _ => None,
        });
        closes.collect()
    }

    /// The line that goes there.
    fn goes(&mut self, to: Way, with: Option<Slot>, value: Option<Expr>) -> StmtKind {
        match (to, with, value) {
            (Way::Behind(way), ..) => {
                StmtKind::Value(Expr::Leave { label: self.way_to(way), value: None })
            }
            (Way::Again(way), ..) => StmtKind::ContinueAt(self.way_to(way)),

            (Way::Cancelled, Some(_), Some(value)) => {
                let store = Expr::Written(vec![
                    Ok("{ __crn_cleanup.replace(Some(Box::new(".into()),
                    Err(value),
                    Ok("))); None }".into()),
                ]);
                StmtKind::Return(Some(store))
            }
            (Way::Cancelled, ..) => StmtKind::Return(Some(Expr::name("None"))),
            (Way::Caller, _, value) => self.returned(match self.raises.is_any() {
                true => Some(Expr::call("Ok", value.unwrap_or(Expr::Unit))),
                false => value,
            }),
            (Way::Failed(exit), Some(error), Some(value)) => self.fails(error, value, exit),
            (Way::Failed(_), ..) => StmtKind::Value(self.no_rust("an error that is not there")),

            (Way::Stop, Some(slot), Some(value)) if self.body.slots[slot].kind == Kind::Value => {
                let template = format!("{}{{}}", self.places.said(self.span));
                let condition = Box::new(Expr::Bool(false));
                StmtKind::Value(Expr::Assert { condition, template, args: vec![value] })
            }
            (Way::Stop, ..) => {
                let line = self.places.line(self.span);
                StmtKind::Value(self.help(Helper::Nothing, vec![line]))
            }
            (Way::Never, ..) => StmtKind::Value(Expr::name("unreachable!()")),
        }
    }

    /// The label of a loop or a scope, to which something goes.
    fn way_to(&mut self, way: usize) -> String {
        let label = format!("way{way}");
        self.labels.insert(label.clone());
        label
    }
}
