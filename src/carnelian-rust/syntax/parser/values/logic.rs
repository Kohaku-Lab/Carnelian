//! What is true, choices, and what to do when a value cannot be had. The first function reads what
//! binds least, and each reads the next one inside.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::{is_keyword, Kind};
use crate::syntax::tree::{Comparison, Expr, ExprKind, Logic, Rescue};
use crate::syntax::write_value;

/// The keywords a value can begin with.
const BEGINS: [&str; 5] = ["None", "True", "False", "lambda", "not"];

impl Parser {
    /// Reads a value.
    pub fn value(&mut self) -> Parsed<Expr> {
        self.handled(true)
    }

    /// Error handlers apply to the whole preceding value, from left to right.
    pub fn handled(&mut self, choice: bool) -> Parsed<Expr> {
        let operand = if choice { Self::choice } else { Self::either };
        let mut left = operand(self)?;
        while self.starts_handler() || self.is_word("fallback") {
            let how = if self.eat_word("fallback") {
                let other =
                    if self.eat_word("pass") { None } else { Some(Box::new(operand(self)?)) };
                Rescue::Fallback(other)
            } else {
                self.step();
                self.rescue()?
            };

            let span = left.span.to(self.behind());
            left = Expr { kind: ExprKind::Rescue { value: Box::new(left), how }, span };
        }

        if self.is_word("or") {
            let at = self.step();
            let next = self.either()?;
            let message = "put the handled value in parentheses before `or`";
            let write = format!("({}) or {}", write_value(&left), write_value(&next));
            return self
                .fail(Diagnostic::new(Wrong::Syntax, at, message).or("group the value", write));
        }
        Ok(left)
    }

    /// A conditional expression, or a lambda with a complete value for its body.
    fn choice(&mut self) -> Parsed<Expr> {
        if self.is_word("lambda") {
            return self.lambda();
        }

        let yes = self.either()?;
        if !self.eat_word("if") {
            return Ok(yes);
        }

        let condition = Box::new(self.either()?);
        if !self.eat_word("else") {
            return self.fail_here("`else` is missing: `a if condition else b`");
        }
        if let Some(way) = self.way_to_leave() {
            let write = format!("if {}:", write_value(&opposite(*condition)));
            return self.no_way(way, write);
        }
        let no = Box::new(self.choice()?);

        let span = yes.span.to(no.span);
        Ok(Expr { kind: ExprKind::Choice { condition, yes: Box::new(yes), no }, span })
    }

    /// The word of a line that leaves, where a value should be.
    pub fn way_to_leave(&self) -> Option<&'static str> {
        ["raise", "return", "continue", "break"].into_iter().find(|word| self.is_word(word))
    }

    /// Says that a line which leaves is no part of a value.
    pub fn no_way<T>(&mut self, way: &str, write: String) -> Parsed<T> {
        let message = format!("`{way}` is a line of its own, and no value");
        let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
        self.fail(wrong.or(format!("ask first, with the `{way}` on the line below"), write))
    }

    /// Reads ordinary `or`, stopping before `or raise` or `or stop`.
    fn either(&mut self) -> Parsed<Expr> {
        let mut left = self.both()?;
        while !self.starts_handler() && self.eat_word("or") {
            let right = self.both()?;
            let span = left.span.to(right.span);
            let kind =
                ExprKind::Logic { op: Logic::Or, left: Box::new(left), right: Box::new(right) };
            left = Expr { kind, span };
        }
        Ok(left)
    }

    /// Whether the next two words name an error handler.
    fn starts_handler(&self) -> bool {
        self.is_word("or")
            && matches!(
                &self.tokens[self.at + 1].kind, Kind::Word(word) if word == "raise" || word == "stop"
            )
    }

    /// Reads the second word of `or stop` or `or raise` and an optional new error.
    fn rescue(&mut self) -> Parsed<Rescue> {
        if self.eat_word("stop") {
            return Ok(Rescue::Stop);
        }
        self.step();

        if (self.is_word("together")
            && matches!(&self.tokens[self.at + 1].kind, Kind::Word(word) if word == "for"))
            || self.is_word("fallback") && self.tokens[self.at + 1].kind != Kind::Mark("(")
        {
            return Ok(Rescue::Pass);
        }

        let has_error = match &self.here().kind {
            Kind::Word(word) => !is_keyword(word) || BEGINS.contains(&word.as_str()),
            Kind::Int(_) | Kind::Float(_) | Kind::FormatBegin | Kind::TemplateBegin => true,
            Kind::Text(_) | Kind::Bytes(_) => true,
            Kind::Mark(mark) => ["(", "[", "{", "-"].contains(mark),
            _ => false,
        };
        Ok(match has_error {
            true => Rescue::Other(Box::new(self.called()?)),
            false => Rescue::Pass,
        })
    }

    /// Reads values with `and` between them.
    fn both(&mut self) -> Parsed<Expr> {
        let mut left = self.inverse()?;

        while self.eat_word("and") {
            let right = self.inverse()?;
            let span = left.span.to(right.span);

            let (left_, right) = (Box::new(left), Box::new(right));
            left = Expr { kind: ExprKind::Logic { op: Logic::And, left: left_, right }, span };
        }

        Ok(left)
    }

    /// Reads a value that may have `not` before it.
    fn inverse(&mut self) -> Parsed<Expr> {
        if !self.is_word("not") {
            return self.compared();
        }

        let start = self.step();
        let inner = self.inverse()?;

        let span = start.to(inner.span);
        Ok(Expr { kind: ExprKind::Not(Box::new(inner)), span })
    }

    /// Reads values with comparisons between them.
    fn compared(&mut self) -> Parsed<Expr> {
        let first = self.sum()?;

        let mut rest = Vec::new();
        while let Some(comparison) = self.comparison()? {
            rest.push((comparison, self.sum()?));
        }

        let Some((_, last)) = rest.last() else {
            return Ok(first);
        };
        let span = first.span.to(last.span);
        Ok(Expr { kind: ExprKind::Compare { first: Box::new(first), rest }, span })
    }

    /// Reads a comparison, if one comes next.
    fn comparison(&mut self) -> Parsed<Option<Comparison>> {
        if let Some(one) = Comparison::MARKS.into_iter().find(|one| self.is_mark(one.mark())) {
            self.step();
            return Ok(Some(one));
        }

        if self.eat_word("is") {
            return Ok(Some(if self.eat_word("not") { Comparison::IsNot } else { Comparison::Is }));
        }

        if self.eat_word("in") {
            return Ok(Some(Comparison::In));
        }
        if self.eat_word("not") {
            if !self.eat_word("in") {
                return self.fail_here("`in` is missing: `a not in b`");
            }
            return Ok(Some(Comparison::NotIn));
        }
        Ok(None)
    }
}

/// What is true exactly where this is not.
fn opposite(condition: Expr) -> Expr {
    let span = condition.span;

    let kind = match condition.kind {
        ExprKind::Not(inner) => return *inner,
        ExprKind::Compare { first, mut rest } => match rest.as_mut_slice() {
            [(op, _)] if op.opposite().is_some() => {
                *op = op.opposite().unwrap_or(*op);
                return Expr { kind: ExprKind::Compare { first, rest }, span };
            }
            _ => ExprKind::Compare { first, rest },
        },
        kind => kind,
    };
    Expr { kind: ExprKind::Not(Box::new(Expr { kind, span })), span }
}
