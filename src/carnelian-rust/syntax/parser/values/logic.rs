//! What is true, choices, and what to do when a value cannot be had. The first function reads what
//! binds least, and each reads the next one inside.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::source::Span;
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
        let no = Box::new(self.choice()?);

        let span = yes.span.to(no.span);
        Ok(Expr { kind: ExprKind::Choice { condition, yes: Box::new(yes), no }, span })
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
        if self.is_word("is") {
            return self.is_none(first);
        }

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

    /// Reads `is None` or `is not None` behind a value.
    fn is_none(&mut self, of: Expr) -> Parsed<Expr> {
        let word = self.step();
        let is_not = self.eat_word("not");
        if !self.is_word("None") {
            return self.no_place(word, is_not);
        }

        let span = of.span.to(self.step());
        Ok(Expr { kind: ExprKind::IsNone { of: Box::new(of), is_not }, span })
    }

    /// Says that `is`, which stands at `span`, is only for `None`. The value to compare with comes next. Only `True` and
    /// `False` are equal to nothing but themselves, as what they are compared with has to be a bool, too.
    fn no_place<T>(&mut self, span: Span, is_not: bool) -> Parsed<T> {
        let message = "`is` asks for the same place, and a value has no place here";
        let wrong = Diagnostic::new(Wrong::Syntax, span, message);
        let sign = if is_not { "!=" } else { "==" };
        let wrong = wrong.or("compare the values", "==");
        let whole = span.to(self.behind());

        let is_bool = self.is_word("True") || self.is_word("False");
        self.fail(if is_bool { wrong.same(whole, sign) } else { wrong.other(whole, sign) })
    }

    /// Reads a comparison, if one comes next.
    fn comparison(&mut self) -> Parsed<Option<Comparison>> {
        if let Some(one) = Comparison::MARKS.into_iter().find(|one| self.is_mark(one.mark())) {
            self.step();
            return Ok(Some(one));
        }

        if self.is_word("is") {
            let span = self.step();
            let is_not = self.eat_word("not");
            return self.no_place(span, is_not);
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
