//! Lines, and the ways out of them.

mod assign;
mod cases;
mod failing;

use crate::program::{Expr, ExprKind, Stmt, StmtKind};
use crate::steps::writer::Writer;
use crate::steps::{Step, Way};

impl Writer {
    /// Line after line.
    pub fn lines(&mut self, lines: &[Stmt]) {
        for line in lines {
            let around = std::mem::replace(&mut self.span, line.span);
            self.line(&line.kind);
            self.span = around;
        }
    }

    /// One line.
    fn line(&mut self, line: &StmtKind) {
        match line {
            StmtKind::Pass | StmtKind::Declare(_) => {}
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
            StmtKind::Return(Some(value)) => self.gives(value),
            StmtKind::Return(None) => self.leave(Way::Caller, None),

            StmtKind::Raise { error, has_cause, exit } => self.raises(error, *has_cause, *exit),
            StmtKind::Again { exit, .. } => {
                let error = self.caught.last().copied();
                self.leave(Way::Failed(*exit), error);
            }
            StmtKind::Try(one) => self.tried(one),
            StmtKind::Assert { condition, message, show_values } => {
                self.asserts(condition, message.as_ref(), *show_values);
            }
            _ => self.assigns(line),
        }
    }

    /// `return value`.
    pub fn gives(&mut self, value: &Expr) {
        let mut with = self.value(value);
        if self.gives_own {
            with = self.hands_over(with);
        }
        self.leave(Way::Caller, Some(with));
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
