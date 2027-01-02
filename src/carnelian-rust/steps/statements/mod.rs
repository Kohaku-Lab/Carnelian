//! Lines, and the ways out of them.
//!
//! - `assign`: a value for a name or a place
//! - `cases`: `match`
//! - `failing`: where errors go, and what happens on the way
//! - `together`: calls that run at the same time
//! - `cancel`: which functions a group of them can cancel

mod assign;
mod cancel;
mod cases;
mod failing;
pub(super) mod readers;
mod together;

pub use cancel::cancellable;

use crate::program::{Expr, ExprKind, Stmt, StmtKind};
use crate::steps::writer::Writer;
use crate::steps::{Make, Slot, Step, Way};
use crate::types::Type;

impl Writer {
    /// Goes on somewhere else unless `on` holds.
    pub fn unless(&mut self, on: Slot, to: Way) {
        let no = self.block(|writer| writer.leave(to, None));
        self.push(Step::Choose { on, yes: Vec::new(), no });
    }

    /// Line after line.
    pub fn lines(&mut self, lines: &[Stmt]) {
        for line in lines {
            let around = std::mem::replace(&mut self.span, line.span);
            self.start_readers();
            self.line(&line.kind);
            self.end_readers();
            self.span = around;
        }
    }

    /// One line.
    fn line(&mut self, line: &StmtKind) {
        match line {
            StmtKind::Pass | StmtKind::Declare(_) => {}
            StmtKind::Exited => self.leave(Way::Ended, None),
            StmtKind::Value(value) => self.done(value),
            StmtKind::Rust(lines) => self.push(Step::Rust(lines.clone())),

            StmtKind::If { condition, body, otherwise } => {
                let on = self.value(condition);
                let yes = self.block(|writer| writer.lines(body));
                let no = self.block(|writer| writer.lines(otherwise));
                self.push(Step::Choose { on, yes, no });
            }
            StmtKind::While { condition, body } => self.repeats(condition, body),
            StmtKind::For { each, body } => {
                self.each(each, &mut |writer, way| writer.in_loop(way, body));
            }
            StmtKind::Match { subject, arms } => self.matches(subject, arms),

            StmtKind::Break => self.leaves_loop(Way::Behind),
            StmtKind::Continue => self.leaves_loop(Way::Again),
            StmtKind::Yield(value) => {
                let item = self.value(value);
                self.push(Step::Suspend(item));
            }
            StmtKind::Return(Some(value)) => self.gives(value),
            StmtKind::Return(None) => self.leave(Way::Caller, None),

            StmtKind::Raise { error, cause, exit } => self.raises(error, cause, *exit),
            StmtKind::Again { exit, .. } => {
                let error = self.caught.last().map(|(slot, _)| *slot);
                self.leave(Way::Failed(*exit), error);
            }
            StmtKind::Together(lines) => self.together(lines),
            StmtKind::Try(one) => self.tried(one),
            StmtKind::Assert { condition, message, show_values } => {
                self.asserts(condition, message.as_ref(), *show_values);
            }
            _ => self.assigns(line),
        }
    }

    /// `return value`.
    pub fn gives(&mut self, value: &Expr) {
        let with = match (self.gives_own.clone(), &value.kind) {
            (None, _) => self.value(value),
            (Some(Type::Tuple(types)), ExprKind::Tuple(parts)) => self.own_parts(types, parts),
            (Some(Type::Tuple(_)), _) => self.misses("a tuple with `own` parts under a name"),

            (Some(_), _) => {
                let with = self.value(value);
                self.hands_over(with)
            }
        };
        // What is done on the way out may give the variable another value.
        let with = if self.closing > 0 { self.still(with) } else { with };
        self.leave(Way::Caller, Some(with));
    }

    /// A tuple of which the caller gets some parts themselves.
    fn own_parts(&mut self, types: Vec<Type>, parts: &[Expr]) -> Slot {
        let mut slots = self.values(parts);
        for (slot, ty) in slots.iter_mut().zip(&types) {
            if matches!(ty, Type::Own(_)) {
                *slot = self.hands_over(*slot);
            }
        }

        let into = self.own_slot(Type::Tuple(types));
        self.push(Step::Make { into, what: Make::Tuple(slots) });
        into
    }

    /// `while`.
    fn repeats(&mut self, condition: &Expr, body: &[Stmt]) {
        let way = self.way();
        let body = self.block(|writer| {
            if !matches!(condition.kind, ExprKind::Bool(true)) {
                let on = writer.value(condition);
                writer.unless(on, Way::Behind(way));
            }
            writer.in_loop(way, body);
        });
        self.push(Step::Loop { way, body });
    }

    /// The lines of a loop.
    fn in_loop(&mut self, way: usize, body: &[Stmt]) {
        self.loops.push(way);
        self.lines(body);
        self.loops.pop();
    }

    /// Goes on at or behind the innermost loop.
    fn leaves_loop(&mut self, to: fn(usize) -> Way) {
        if let Some(way) = self.loops.last().copied() {
            self.leave(to(way), None);
        }
    }
}
