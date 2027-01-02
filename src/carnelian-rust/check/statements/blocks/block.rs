//! Blocks, and one line of them.

use crate::check::checker::Checker;
use crate::check::failing::Written;
use crate::check::flow::{given_by, Readers};
use crate::check::values::given_in;
use crate::diagnostics::Kind;
use crate::program::{Stmt, StmtKind};
use crate::source::Span;
use crate::syntax::tree;

impl Checker {
    /// The lines of a block.
    pub fn block(&mut self, lines: &[tree::Stmt]) -> Vec<Stmt> {
        let mut block = Vec::new();
        let mut readers = Readers::default();
        let mut skip = 0;

        for (at, line) in lines.iter().enumerate() {
            if at < skip {
                continue;
            }

            let rest = &lines[at..];
            let folded = self
                .list_update(rest)
                .map(|stmt| (stmt, 3))
                .or_else(|| self.popped_item(rest).map(|stmt| (stmt, 2)));
            let line = if let Some((line, count)) = &folded {
                skip = at + count;
                line
            } else {
                line
            };

            self.line = line.span.start;

            for kind in self.statement(line) {
                let mut made = Stmt { kind, span: line.span };
                let is_whole = matches!(made.kind, StmtKind::Value(_));
                made.values().into_iter().for_each(|value| self.parts_stay(value, is_whole));

                if let StmtKind::Value(value) = &made.kind {
                    self.part_alone(value);
                }
                readers.observe(self, &made);
                self.recover_job(&mut block, &mut made);
                block.push(made);
            }
        }

        readers.close(self);
        block
    }

    /// What one line becomes.
    fn statement(&mut self, line: &tree::Stmt) -> Vec<StmtKind> {
        match &line.kind {
            tree::StmtKind::Pass => vec![],
            tree::StmtKind::Rust(lines) => {
                self.sees_no_constant(line.span);
                self.invalidate_all_fields();
                vec![StmtKind::Rust(lines.clone())]
            }

            tree::StmtKind::Break => self.exit(StmtKind::Break, "break", line.span),
            tree::StmtKind::Continue => self.exit(StmtKind::Continue, "continue", line.span),
            tree::StmtKind::Yield(value) => vec![self.yield_item(value, line.span)],
            tree::StmtKind::Return(value) => {
                let lines = self.returned(value.as_ref(), line.span);
                if !matches!(lines.last(), Some(StmtKind::Exited)) {
                    self.leaves(0);
                }
                lines
            }

            tree::StmtKind::Raise { .. } if self.own_source.python => {
                // Only the original function constructs the exception, on replay.
                let asked = tree::Expr { kind: tree::ExprKind::Bool(false), span: line.span };
                vec![self.asserted(&asked, None)]
            }
            tree::StmtKind::Raise { error, cause } => {
                vec![self.raised_line(error.as_ref(), cause.as_ref(), line.span)]
            }
            tree::StmtKind::Assert { condition, message } => {
                vec![self.asserted(condition, message.as_ref())]
            }

            tree::StmtKind::Value(value) => self.expression_statement(value),

            tree::StmtKind::Declare { name, ty } => vec![self.declare_local(name, ty)],
            tree::StmtKind::Assign { name, ty, value } => {
                self.assigned_line(name, ty.as_ref(), value)
            }
            tree::StmtKind::Unpack { target, rest, value } => self.unpack(target, *rest, value),
            tree::StmtKind::Put { place, value } => self.put(place, value),
            tree::StmtKind::Update { place, op, value } => {
                self.update(place, *op, value, line.span)
            }
            tree::StmtKind::Delete(place) => self.delete(place),
            tree::StmtKind::Function(one) => self.inner_function(one),

            _ => self.with_lines_below(line),
        }
    }

    /// What a line becomes that has others below it.
    fn with_lines_below(&mut self, line: &tree::Stmt) -> Vec<StmtKind> {
        match &line.kind {
            tree::StmtKind::Together(body) => vec![self.together(body, line.span)],
            tree::StmtKind::If { branches, otherwise } => self.branches(branches, otherwise),
            tree::StmtKind::While { condition, body } => self.test_loop(condition, body, line.span),
            tree::StmtKind::For { target, source, body } => {
                vec![self.for_loop(target, source, body, line.span)]
            }

            tree::StmtKind::Try { .. } if self.own_source.python => {
                self.wrong(Kind::Syntax, line.span, "exception handlers need Python");
                vec![]
            }
            tree::StmtKind::Try { body, handlers, otherwise, finally } => {
                let bound = || given_in(std::slice::from_ref(line));
                let given = given_by(line, &|one| self.exits_behind(one, bound));
                let mut lines = self.declare_all(given, Some(line.span.end));

                lines.push(self.trying(&Written { body, handlers, otherwise, finally }));
                self.closes(finally, line.span.end);
                lines
            }

            tree::StmtKind::With { .. } => {
                self.wrong(Kind::Syntax, line.span, "`with` is not there yet");
                vec![]
            }
            tree::StmtKind::Match { subject, arms, taker } => {
                self.matched(subject, arms, taker.as_deref(), line.span)
            }
            _ => unreachable!("only lines with others below them come here"),
        }
    }

    /// `break` or `continue`, which `word` says.
    fn exit(&mut self, kind: StmtKind, word: &str, span: Span) -> Vec<StmtKind> {
        let state = self.state.clone();
        self.leaves_in_loop();

        match self.loops.last_mut() {
            Some(around) => around.exits.push(state),
            None => self.wrong(Kind::Syntax, span, format!("`{word}` stands in no loop")),
        }
        vec![kind]
    }
}
