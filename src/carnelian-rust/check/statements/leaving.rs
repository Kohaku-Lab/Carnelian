//! What a function gives, and what it counts on.

use crate::check::checker::Checker;
use crate::check::failing::Accepts;
use crate::diagnostics::Kind;
use crate::program::{ExprKind, StmtKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// `assert condition, message`, which ends the program when the condition does not hold.
    pub fn asserted(&mut self, asked: &tree::Expr, message: Option<&tree::Expr>) -> StmtKind {
        let condition = self.condition(asked);
        if !condition.changed_places().is_empty() {
            let message = "an `assert` only looks at things, and this changes something".to_owned();
            self.wrong_type(asked.span, message, "do it before", "found = ...".to_owned());
        }

        let message = self.supposing(asked, false, |checker| {
            message.map(|message| {
                checker.expected(message, &Type::Str, |given| {
                    format!("what an `assert` says is str, and this is {given}")
                })
            })
        });
        self.assume(asked, true);

        let test = match &condition.kind {
            ExprKind::Not(inner) => inner.as_ref(),
            _ => &condition,
        };
        let show_values =
            message.is_none() && test.children().iter().all(|part| self.can_show(&part.ty));
        if show_values {
            test.children().iter().for_each(|part| self.note_shown(&part.ty, part.span));
        }
        StmtKind::Assert { condition, message, show_values }
    }

    /// A `return`, which gives what the function promises.
    pub fn returned(&mut self, value: Option<&tree::Expr>, line: Span) -> Vec<StmtKind> {
        if self.yields.is_some() && value.is_some() {
            let message = "a producing function can only return without a value".to_owned();
            self.wrong_type(line, message, "give one item", "yield ...".to_owned());
            return vec![StmtKind::Return(None)];
        }

        let (gives, numbers) = (self.gives.clone(), self.numbers);
        let differs = |given: &Type| {
            format!(
                "the function gives {}, and this is {}",
                numbers.shown(&gives),
                numbers.shown(given)
            )
        };

        let Some(value) = value else {
            if !gives.takes(&Type::None) {
                self.wrong(Kind::Type, line, differs(&Type::None));
            }
            return vec![StmtKind::Return(None)];
        };

        if self.exits(value) {
            return vec![StmtKind::Value(self.last_value(value)), StmtKind::Exited];
        }
        if self.probing_return(value) {
            return vec![StmtKind::Return(None)];
        }
        if self.guessed.as_ref().is_some_and(|(span, _)| *span == value.span) {
            let value = self.value(value);
            self.guessed = Some((value.span, value.ty.clone()));
            return vec![StmtKind::Return(Some(value))];
        }

        if gives != Type::None {
            let value = self.expected(value, &gives, differs);
            self.callback_at(&value, &gives, Accepts::Result);
            self.hands_back(&value);
            return vec![StmtKind::Return(Some(value))];
        }

        self.returned_by_nothing(value)
    }

    /// A `return` with something behind it, in a function that gives nothing.
    fn returned_by_nothing(&mut self, value: &tree::Expr) -> Vec<StmtKind> {
        if matches!(value.kind, tree::ExprKind::None) {
            return vec![StmtKind::Return(None)];
        }

        let value = self.last_value(value);
        if self.never_comes_back(&value) {
            return vec![StmtKind::Value(value), StmtKind::Exited];
        }

        let given = &value.ty;
        if !self.gives.takes(given) {
            let message = format!("this gives {given}, and the function gives nothing");
            let write = format!("-> {given}:");
            self.wrong_type(value.span, message, "say so in its first line", write);
        }
        vec![StmtKind::Return(Some(value))]
    }
}
