//! Blocks, and one line of them.

use crate::check::checker::Checker;
use crate::check::failing::Written;
use crate::check::flow::given_by;
use crate::diagnostics::Kind;
use crate::program::{Stmt, StmtKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// The lines of a block.
    pub fn block(&mut self, lines: &[tree::Stmt]) -> Vec<Stmt> {
        let mut block = Vec::new();
        let start = self.found.len();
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

            let before: Vec<bool> = self.loops.iter().map(|one| one.is_ending).collect();
            self.ends_loops(&lines[at..]);
            self.line = line.span.start;
            let last = self.appended_row(block.last(), line);
            self.state.heap.begin_line();
            self.state.heap.results.extend(last);
            if !line.blocks().is_empty() {
                self.let_go();
            }

            for kind in self.statement(line) {
                let made = Stmt { kind, span: line.span };
                made.values().into_iter().for_each(|value| self.settled(value));
                let is_whole = matches!(made.kind, StmtKind::Value(_));
                made.values().into_iter().for_each(|value| self.parts_stay(value, is_whole));

                if let StmtKind::Value(value) = &made.kind {
                    self.part_alone(value);
                    self.forget_cleared(value);
                }
                block.push(made);
            }
            self.loops.iter_mut().zip(before).for_each(|(one, before)| one.is_ending = before);
        }

        if self.found.len() > start {
            self.suggest_entry(lines, start);
        }
        block
    }

    /// Notes which loops are over behind the first of these lines, whatever happens in it.
    fn ends_loops(&mut self, lines: &[tree::Stmt]) {
        // An error may stay in the loop, and an inner function leaves none.
        if !self.tries.is_empty() || !self.inside.is_empty() {
            return;
        }

        for (at, line) in lines.iter().enumerate() {
            let ends = match line.kind {
                tree::StmtKind::Return(_) | tree::StmtKind::Raise { .. } => self.loops.len(),
                tree::StmtKind::Break => 1,
                _ if goes_on(line) => return,
                _ => continue,
            };

            let immediate = at <= 1 && lines[0].blocks().is_empty();
            for around in self.loops.iter_mut().rev().take(ends) {
                let lists = around.places.iter().all(|one| matches!(one.place.ty, Type::List(_)));
                around.is_ending = immediate || lists;
            }
            return;
        }
    }

    /// What one line becomes.
    fn statement(&mut self, line: &tree::Stmt) -> Vec<StmtKind> {
        match &line.kind {
            tree::StmtKind::Pass => vec![],
            tree::StmtKind::Rust(lines) => {
                self.sees_no_constant(line.span);
                self.changes_all_that_is_lent();
                self.invalidate_all_fields();
                vec![StmtKind::Rust(lines.clone())]
            }

            tree::StmtKind::Break => self.exit(StmtKind::Break, "break", line.span),
            tree::StmtKind::Continue => self.exit(StmtKind::Continue, "continue", line.span),
            tree::StmtKind::Return(value) => {
                let line = self.returned(value.as_ref(), line.span);
                self.leaves(0);
                vec![line]
            }

            tree::StmtKind::Raise { error, cause } => {
                vec![self.raised_line(error, cause.as_ref(), line.span)]
            }
            tree::StmtKind::Assert { condition, message } => {
                vec![self.asserted(condition, message.as_ref())]
            }

            tree::StmtKind::Value(value) if matches!(value.kind, tree::ExprKind::None) => vec![],
            tree::StmtKind::Value(value) => {
                let before = self.found.len();
                let checked = self.value(value);
                if before == self.found.len() {
                    self.use_result(&checked, value);
                }
                vec![StmtKind::Value(checked)]
            }

            tree::StmtKind::Assign { name, ty, value } => {
                vec![self.assign(name, ty.as_ref(), value)]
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
            tree::StmtKind::If { branches, otherwise } => self.branches(branches, otherwise),
            tree::StmtKind::While { condition, body } => {
                vec![self.while_loop(condition, body, line.span)]
            }
            tree::StmtKind::For { target, source, body } => {
                vec![self.for_loop(target, source, body, line.span)]
            }

            tree::StmtKind::Try { body, handlers, otherwise, finally } => {
                let mut lines = Vec::new();
                for (text, name) in given_by(line) {
                    let is_held = self.is_only_held(text, name.span.start, Some(line.span.end));
                    if !self.names.contains_key(text) && !is_held {
                        lines.push(self.declare(&name));
                    }
                }
                lines.push(self.trying(&Written { body, handlers, otherwise, finally }));
                self.closes(finally, line.span.end);
                lines
            }

            tree::StmtKind::With { .. } => {
                self.wrong(Kind::Syntax, line.span, "`with` is not there yet");
                vec![]
            }
            tree::StmtKind::Match { subject, arms, .. } => self.matched(subject, arms, line.span),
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

/// Whether a loop may begin its next turn in this line, or one below it.
fn goes_on(line: &tree::Stmt) -> bool {
    matches!(line.kind, tree::StmtKind::Continue)
        || line.blocks().into_iter().flatten().any(goes_on)
}
