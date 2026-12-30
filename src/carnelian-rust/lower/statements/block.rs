//! Blocks, and one line of them.

use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::lower::declarations::Lowerer;
use crate::lower::statements::cases::give_from_match;
use crate::program::{self, ExprKind};
use crate::types::Type;

impl Lowerer<'_> {
    /// The lines of a function.
    pub fn body(&mut self, function: &program::Function) -> Vec<Stmt> {
        if program::by_steps() {
            return self.stepped(function);
        }

        let lines = &function.body;
        let mut body = self.block(lines);

        // A function that may fail says at its end that it did not.
        let is_over = lines.iter().any(program::Stmt::ends_block);
        if !is_over && self.raises.is_some() {
            let kind = StmtKind::Return(Some(self.well(Expr::Unit)));
            let span = lines.last().map_or(function.span, |last| last.span);
            body.push(Stmt { kind, span });
        }

        end_without_return(&mut body);
        body
    }

    /// The lines of a block, up to the first that ends it.
    pub fn block(&mut self, lines: &[program::Stmt]) -> Vec<Stmt> {
        let reached = match lines.iter().position(program::Stmt::ends_block) {
            Some(end) => &lines[..=end],
            None => lines,
        };

        let mut block = Vec::new();
        let mut asked = Vec::new();
        let known = self.unset.len();
        for (at, line) in reached.iter().enumerate() {
            if let program::StmtKind::Rust(lines) = &line.kind {
                block.extend(lines.iter().map(|one| {
                    let kind = if one.in_text { StmtKind::RustInText } else { StmtKind::Rust };
                    Stmt { kind: kind(one.text.clone()), span: one.span }
                }));
                continue;
            }

            if let Some((kind, saved)) = self.some_or_leave(line, &reached[at + 1..]) {
                block.push(Stmt { kind, span: line.span });
                asked.push(saved);
                continue;
            }

            let made = self.statement(line);
            match line.kind {
                program::StmtKind::Declare(var) => self.unset.push(var),
                _ => self.unset.truncate(known),
            }
            block.extend(made.into_iter().map(|kind| Stmt { kind, span: line.span }));
        }

        // Restore previous `asked` entries behind the block.
        self.restore_asked(asked);
        give_from_match(block)
    }

    /// The lines of Rust for one line.
    fn statement(&mut self, line: &program::Stmt) -> Vec<StmtKind> {
        match &line.kind {
            program::StmtKind::Pass | program::StmtKind::Rust(_) => vec![],
            program::StmtKind::Break => self.out_of_loop(true, line.span),
            program::StmtKind::Continue => self.out_of_loop(false, line.span),
            program::StmtKind::Value(value) => self.alone(value),
            program::StmtKind::Return(value) => self.returned(value.as_ref()),
            program::StmtKind::Raise { error, has_cause, exit } => {
                self.raised(error, *has_cause, *exit)
            }

            program::StmtKind::Again { error, exit } => self.raised_again(error, *exit),
            program::StmtKind::Try(one) => self.trying(one, line.span),
            program::StmtKind::Assert { condition, message, show_values } => {
                vec![self.asserted(condition, message.as_ref(), *show_values, line.span)]
            }

            program::StmtKind::Declare(var) => self.declare(*var),
            program::StmtKind::Set { var, value, is_first } => self.set(*var, value, *is_first),
            program::StmtKind::Unpack { slot, value } => self.unpacked(slot, value),
            program::StmtKind::Put { place, value } => self.put(place, value),
            program::StmtKind::Update { .. } => unreachable!("only the steps get such a line"),
            program::StmtKind::Swap { of, first, second } => {
                self.swapped(of, first, second, line.span)
            }
            program::StmtKind::Delete(place) => self.delete(place),

            program::StmtKind::If { condition, body, otherwise } => {
                vec![self.branches(condition, body, otherwise)]
            }
            program::StmtKind::While { condition, body } => {
                vec![self.while_loop(condition, body, line.span)]
            }
            program::StmtKind::For { each, body } => vec![self.for_loop(each, body)],
            program::StmtKind::Match { subject, arms } => self.matched(subject, arms),
        }
    }

    /// A value nobody takes.
    fn alone(&mut self, value: &program::Expr) -> Vec<StmtKind> {
        let made = match &value.kind {
            // Nobody asks what a crate gives or what a function lends, so it stays as it is.
            ExprKind::Handled { call, raises, how, exit }
                if matches!(call.kind, ExprKind::Rust(_)) || call.lends().is_some() =>
            {
                self.handled(call, raises, (how, *exit), value.span)
            }

            _ if value.lends().is_some() => self.call_itself(value),
            _ => self.plain(value),
        };
        let does_something = value.does_something();

        let (mut lines, last) = apart(made);
        let is_rust = matches!(value.kind, ExprKind::Rust(_));
        let is_part = matches!(&value.kind, ExprKind::Rust(call) if call.gives_part());

        match last {
            _ if is_part => lines.push(StmtKind::Value(last)),
            _ if is_rust && value.ty != Type::None => lines.push(StmtKind::Unused(last)),
            Expr::Unit => {}

            Expr::Try(_) => lines.push(StmtKind::Value(last)),
            Expr::Call { .. } | Expr::Method { .. } | Expr::Help { .. } | Expr::Format { .. }
                if does_something || value.ty == Type::None =>
            {
                lines.push(StmtKind::Value(last));
            }
            _ => lines.push(StmtKind::Unused(last)),
        }
        lines
    }
}

/// The lines of a block and its value, or no lines and the value itself.
pub fn apart(value: Expr) -> (Vec<StmtKind>, Expr) {
    match value {
        Expr::Block { body, value } => (body.into_iter().map(|line| line.kind).collect(), *value),
        value => (vec![], value),
    }
}

/// Writes a `return` on the last line the way Rust does: as the value of the block.
pub fn end_without_return(body: &mut Vec<Stmt>) {
    let Some((last, before)) = body.split_last_mut() else {
        return;
    };
    if let Some(Stmt { kind: StmtKind::Collect { is_known, .. }, .. }) = before.last_mut() {
        *is_known = true;
    }

    match &mut last.kind {
        StmtKind::If { body, otherwise, .. } if !otherwise.is_empty() => {
            end_without_return(body);
            end_without_return(otherwise);
        }

        StmtKind::Match { arms, .. } => {
            arms.iter_mut().for_each(|arm| end_without_return(&mut arm.body));
        }

        StmtKind::Return(value) => match value.take() {
            Some(value) => last.kind = StmtKind::Last(value),
            None => {
                body.pop();
            }
        },
        _ => {}
    }
}
