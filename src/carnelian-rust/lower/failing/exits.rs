//! Ways out of a `try`, of a loop and of a function.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Stmt, StmtKind};
use crate::lower::statements::apart;
use crate::program::{self, Exit, ExprKind, FileCall, RustName};
use crate::source::Span;
use crate::types::short;

/// A `try` whose lines are written.
pub struct Trying {
    pub number: usize,
    /// For each `except` the errors that it gets, and whether it can only be one.
    pub handlers: Vec<(Vec<String>, bool)>,
    /// Whether its lines always leave it with an error, or go further away.
    pub is_left: bool,
}

/// Lines that stand behind a `finally`, while what is before them is written.
pub struct AtLast {
    pub label: String,
    pub lines: Vec<program::Stmt>,
    /// How many loops and how many `try` with an `except` are around it.
    pub loops: usize,
    pub tries: usize,
    /// Whether nothing comes to the end of what is before them.
    pub is_left: bool,
}

/// A loop whose lines are written.
pub struct Looping {
    pub label: String,
    /// How many blocks with a label are around it.
    pub blocks: usize,
    /// Whether something names the loop to leave it.
    pub is_named: bool,
}

impl Lowerer<'_> {
    /// `raise error`.
    pub fn raised(&mut self, error: &program::Expr, has_cause: bool, exit: Exit) -> Vec<StmtKind> {
        let name = error.ty.key().unwrap_or_default().to_owned();

        let (mut lines, mut made) = apart(self.plain(error));
        if let (true, Some(cause)) = (has_cause, self.causes.last()) {
            made = made.method("because", vec![Expr::name(cause)]);
        }
        lines.extend(self.thrown(made, &name, exit));
        lines
    }

    /// `raise` alone, which lets the error that came go on.
    pub fn raised_again(&mut self, error: &str, exit: Exit) -> Vec<StmtKind> {
        let cause = self.causes.last().map_or(Expr::Unit, |name| Expr::name(name));
        self.thrown(cause, error, exit)
    }

    /// The lines that go away with an error, which is called `name`.
    fn thrown(&mut self, error: Expr, name: &str, exit: Exit) -> Vec<StmtKind> {
        let Exit::Try(number) = exit else {
            let error = self.as_result(error);
            return vec![self.go(error)];
        };

        // What stands behind a `finally` on the way there is done with the error at hand.
        let at = self.tries.iter().position(|one| one.number == number).unwrap_or_default();
        let passed = self.at_last.iter().filter(|one| one.tries > at);
        let passed: Vec<Vec<program::Stmt>> = passed.map(|one| one.lines.clone()).collect();
        if passed.is_empty() {
            return vec![StmtKind::Value(self.to_try(error, name, number))];
        }

        let held = self.plan.fresh("raised");
        let value = Some(error);
        let mut lines = vec![StmtKind::Let { mutable: false, name: held.clone(), ty: None, value }];
        lines.extend(self.on_the_way(&passed));
        lines.push(StmtKind::Value(self.to_try(Expr::Name(held), name, number)));
        lines
    }

    /// The lines behind each of these `finally`, from the inside out.
    fn on_the_way(&mut self, passed: &[Vec<program::Stmt>]) -> Vec<StmtKind> {
        // They are on their way out themselves now.
        let held = std::mem::take(&mut self.at_last);

        // What only has to be dropped is gone with its block, and a loop may still look into it here.
        let passed = passed.iter().rev().filter(|finally| !finally.iter().all(is_drop));
        let blocks = passed.flat_map(|finally| self.block(finally));
        let lines = blocks.map(|line| line.kind).collect();
        self.at_last = held;
        lines
    }

    /// The value that goes away with an error where a value would stand.
    pub fn thrown_inside(&mut self, error: Expr, name: &str, exit: Exit, span: Span) -> Expr {
        let mut lines = self.thrown(error, name, exit);
        let last = match lines.pop() {
            Some(StmtKind::Return(Some(given))) => Expr::Return(Box::new(given)),
            Some(StmtKind::Value(leaves)) => leaves,
            _ => unreachable!("an error goes away with a value"),
        };

        if lines.is_empty() {
            return last;
        }
        let body = lines.into_iter().map(|kind| Stmt { kind, span }).collect();
        Expr::Block { body, value: Box::new(last) }
    }

    /// An error as the result of the function.
    fn as_result(&self, error: Expr) -> Expr {
        Expr::call(
            "Err",
            match self.raises_several {
                true => error.method("into", vec![]),
                false => error,
            },
        )
    }

    /// `break 'tried error`, for the `except` that is for the error.
    fn to_try(&self, error: Expr, name: &str, number: usize) -> Expr {
        let one = self.tries.iter().find(|one| one.number == number);
        let one = one.unwrap_or_else(|| unreachable!("an error goes to a `try` around it"));

        let is_it = |(errors, _): &&(Vec<String>, bool)| errors.iter().any(|one| one == name);
        let (errors, is_one) = match one.handlers.iter().find(is_it) {
            Some(handler) => handler,
            None => unreachable!("an error comes only where an `except` is for it"),
        };

        let mut value = if *is_one { error } else { error.method("into", vec![]) };
        if one.handlers.len() > 1 {
            value = Expr::call(&format!("Failed{number}::{}", case_name(errors)), value);
        }
        if !one.is_left {
            value = Expr::call("Some", value);
        }
        Expr::Leave { label: format!("tried{number}"), value: Some(Box::new(value)) }
    }

    /// Whether these errors all come to one `except` that is for several.
    pub fn is_for_all(&self, errors: &[String], number: usize) -> bool {
        let mut handlers = self.tries.iter().filter(|one| one.number == number);
        let one = handlers.next().into_iter().flat_map(|one| &one.handlers);
        one.into_iter()
            .any(|(all, is_one)| !is_one && errors.iter().all(|error| all.contains(error)))
    }

    /// `return result`, by way of every `finally` around.
    pub fn go(&self, result: Expr) -> StmtKind {
        match self.at_last.last() {
            None => StmtKind::Return(Some(result)),
            Some(one) => {
                let value = if one.is_left { result } else { Expr::call("Some", result) };
                let (label, value) = (one.label.clone(), Some(Box::new(value)));
                StmtKind::Value(Expr::Leave { label, value })
            }
        }
    }

    /// Whether the function has to do something on the way out.
    pub fn is_held(&self) -> bool {
        !self.at_last.is_empty()
    }

    /// `break` or `continue`, with what stands behind `finally` before it.
    pub fn out_of_loop(&mut self, is_break: bool, span: Span) -> Vec<StmtKind> {
        let depth = self.loops.len();
        let passed = self.at_last.iter().filter(|one| one.loops == depth);
        let passed: Vec<Vec<program::Stmt>> = passed.map(|one| one.lines.clone()).collect();
        let mut lines = self.on_the_way(&passed);
        debug_assert!(span.start <= span.end);

        // A block with a label is between here and the loop, so that has to have a name.
        let blocks = self.blocks;
        let label = self.loops.last_mut().filter(|one| one.blocks < blocks).map(|one| {
            one.is_named = true;
            one.label.clone()
        });

        lines.push(match (is_break, label) {
            (true, Some(label)) => StmtKind::Value(Expr::Leave { label, value: None }),
            (true, None) => StmtKind::Break,
            (false, Some(label)) => StmtKind::ContinueAt(label),
            (false, None) => StmtKind::Continue,
        });
        lines
    }

    /// Writes the lines of a loop. Gives the name that something in them calls it by.
    pub fn in_loop(&mut self, body: &[program::Stmt]) -> (Option<String>, Vec<Stmt>) {
        self.count_of_loops += 1;
        let label = format!("loop{}", self.count_of_loops);
        self.loops.push(Looping { label, blocks: self.blocks, is_named: false });

        let body = self.block(body);
        let one = self.loops.pop().filter(|one| one.is_named);
        (one.map(|one| one.label), body)
    }
}

/// Whether a line only drops what a `with` held.
fn is_drop(line: &program::Stmt) -> bool {
    match &line.kind {
        program::StmtKind::Value(program::Expr { kind: ExprKind::Rust(call), .. }) => {
            matches!(call.name, RustName::OfFile(FileCall::Drop))
        }
        _ => false,
    }
}

/// The case for errors that go to one `except`.
pub fn case_name(errors: &[String]) -> String {
    errors.iter().map(|error| short(error)).collect::<Vec<_>>().join("Or")
}
