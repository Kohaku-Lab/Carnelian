//! The ways out of a line, past everything that runs on the way.

use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, Stmt, StmtKind};
use crate::program::Exit;
use crate::steps::{Kind, Line, Slot, Way};

/// Something around a line that a way out of it passes.
#[derive(Clone, Copy, Debug)]
pub enum Frame<'a> {
    /// A loop or a scope with its number.
    Way(usize),
    /// Lines that run on every way out.
    Closes(&'a [Line]),
    /// A `try` with its number.
    Catch(usize),
}

impl<'a> Plain<'a> {
    /// Goes on somewhere else. The value is there before anything runs on the way.
    pub fn leave(&mut self, line: &Line, to: Way, with: Option<Slot>) -> Vec<Stmt> {
        let span = self.span;
        let mut value = with.map(|_| self.given(line, 0));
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
            lines.extend(self.lines(closes));
            if crate::steps::ends(closes) {
                self.frames = around;
                return lines;
            }
        }

        self.frames = around;
        self.span = span;
        let goes = self.goes(to, with, value);
        lines.push(self.at_hand(goes));
        lines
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

            (Way::Caller, _, value) => StmtKind::Return(match self.raises.is_any() {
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
