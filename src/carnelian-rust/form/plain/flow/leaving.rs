//! The ways out of a line, past everything that runs on the way.

use crate::form::plain::flow::closing::{Exits, Route};
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, Stmt, StmtKind};
use crate::program::Exit;
use crate::steps::{Kind, Line, Slot, Step, Way};
use crate::types::Type;

/// Something around a line that a way out of it passes.
#[derive(Clone, Debug)]
pub enum Frame<'a> {
    /// A loop or a scope with its number.
    Way(usize),
    /// Lines that run on the single way out of their body.
    Closes(&'a [Line]),
    /// A `try` with its number.
    Catch(usize),
    /// The destinations that pass one cleanup.
    Joining(Exits),
    /// Only the caller's return value or its declared errors leave the body.
    Result { label: String, through: bool },
    /// A cleanup that can still replace the pending transfer.
    Closing(Exits),
}

impl<'a> Plain<'a> {
    /// Goes on somewhere else. The value is there before anything runs on the way.
    pub fn leave(&mut self, line: &Line, to: Way, with: Option<Slot>) -> Vec<Stmt> {
        let value = with.map(|_| self.given(line, 0));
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

    /// Leaves for `to`, up to the first scope on the way that has to be closed. `known` is the
    /// error, where a group has chosen one of several already.
    pub(in crate::form::plain) fn deliver(
        &mut self,
        to: Way,
        with: Option<Slot>,
        value: Option<Expr>,
        known: Option<&str>,
    ) -> Vec<Stmt> {
        if to == Way::Ended {
            return Vec::new();
        }

        let Some(at) = self.crosses(to) else {
            let goes = self.final_exit(to, with, value, known);
            return vec![self.at_hand(goes)];
        };
        if let Frame::Result { label, through } = &self.frames[at] {
            let value = value.unwrap_or(Expr::Unit);
            let result = if to == Way::Caller {
                Expr::call("Ok", if *through { Expr::call("Some", value) } else { value })
            } else {
                Expr::call("Err", value.method("into", vec![]))
            };
            let leave = Expr::Leave { label: label.clone(), value: Some(Box::new(result)) };
            return vec![self.at_hand(StmtKind::Value(leave))];
        }

        let route = self.route(to, with, known);
        if let Frame::Joining(exits) = &mut self.frames[at] {
            let left = exits.leave(route, value);
            return vec![self.at_hand(left)];
        }

        let span = self.span;
        let mut inside = self.frames.split_off(at);
        let lines = match &inside[0] {
            Frame::Closes(closes) => self.single_close(&route, value, closes),
            Frame::Closing(exits) => self.replacing(exits, &route, value),
            _ => Vec::new(),
        };
        self.frames.append(&mut inside);
        self.span = span;
        lines
    }

    /// A call whose success value is unused and whose error goes straight to the result block.
    pub(super) fn direct_failure(&self, into: Option<Slot>, error: Slot, failed: &[Line]) -> bool {
        let unused = |i: Slot| self.unread[i] && self.body.slots[i].ty == Type::None;
        if !self.questions || !into.is_none_or(unused) {
            return false;
        }
        let [line] = failed else { return false };
        let Step::Leave { to: Way::Failed(Exit::Caller), with: Some(s) } = line.step else {
            return false;
        };
        s == error
            && self
                .crosses(Way::Failed(Exit::Caller))
                .is_some_and(|i| matches!(self.frames[i], Frame::Result { .. }))
    }

    /// A conditional transfer of only the failure case.
    pub(super) fn error_only(&mut self, error: Slot, made: Expr, failed: &'a [Line]) -> StmtKind {
        let pattern = format!("Err({})", self.names.of(error));
        let condition = Expr::IsLet { pattern, value: Box::new(made) };
        let body = self.lines(failed);
        StmtKind::If { condition, body, otherwise: vec![] }
    }

    /// The payload type at one departure; a selected error already has its concrete type.
    fn route(&self, to: Way, slot: Option<Slot>, known: Option<&str>) -> Route {
        let errors = match (to, slot, known) {
            (_, _, Some(one)) => vec![one.to_owned()],
            (Way::Failed(_) | Way::Cancelled, Some(slot), None) => self.errors_in(slot),
            _ => Vec::new(),
        };
        let source =
            slot.filter(|_| errors.len() > 1).and_then(|s| self.raised_by.get(&s).cloned());
        Route { to, slot, known: known.map(str::to_owned), errors, source }
    }

    /// The first cleanup on this path, stopping at an enclosing loop or handler.
    fn crosses(&self, to: Way) -> Option<usize> {
        if matches!(to, Way::Stop | Way::Never | Way::Ended) {
            return None;
        }

        for (at, frame) in self.frames.iter().enumerate().rev() {
            match (to, frame) {
                (Way::Behind(way) | Way::Again(way), Frame::Way(one)) if way == *one => break,
                (Way::Failed(Exit::Try(n)), Frame::Catch(one)) if n == *one => break,
                (_, Frame::Joining(_) | Frame::Result { .. }) => return Some(at),
                (_, Frame::Closes(lines)) if !lines.is_empty() => return Some(at),
                (Way::Failed(_), Frame::Closing(_)) => return Some(at),
                _ => {}
            }
        }
        None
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
            (Way::Cancelled | Way::Caller, _, None) if self.output.is_some() => {
                StmtKind::Return(Some(Expr::call("Ok", Expr::Unit)))
            }
            (Way::Cancelled, _, Some(value)) if self.output.is_some() => match known {
                Some(error) => self.sends(error, value, Exit::Caller),
                None => self.fails(with.expect("a closing error"), value, Exit::Caller),
            },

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
            (Way::Never | Way::Ended, ..) => StmtKind::Value(Expr::name("unreachable!()")),
        }
    }

    /// The label of a loop or a scope, to which something goes.
    fn way_to(&mut self, way: usize) -> String {
        let label = format!("way{way}");
        self.labels.insert(label.clone());
        label
    }
}
