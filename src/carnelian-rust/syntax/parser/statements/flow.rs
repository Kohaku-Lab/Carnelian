//! Lines with a block below them: `if`, `while` and `for`, and others.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Pattern, StmtKind};

impl Parser {
    /// Reads such a line with its blocks, if one stands here.
    pub fn flow(&mut self) -> Parsed<Option<StmtKind>> {
        if self.eat_word("if") {
            return self.branches().map(Some);
        }
        if self.eat_word("try") {
            return self.trying().map(Some);
        }
        if self.eat_word("with") {
            return self.with().map(Some);
        }
        if self.eat_word("match") {
            return self.cases().map(Some);
        }

        if self.is_word("together") && matches!(self.tokens[self.at + 1].kind, Kind::Mark(":")) {
            self.step();
            return Ok(Some(StmtKind::Together(self.block("`together`")?)));
        }

        if self.eat_word("while") {
            let condition = self.condition()?;
            let body = self.block("`while`")?;
            if self.is_word("else") {
                return self.no_loop_else("while");
            }
            return Ok(Some(StmtKind::While { condition, body }));
        }

        if self.eat_word("for") {
            let target = self.pattern()?;
            if !self.eat_word("in") {
                return self.fail_here("`in` is missing after the name for each item");
            }

            let source = self.value()?;
            let body = self.block("`for`")?;
            if self.is_word("else") {
                return self.no_loop_else("for");
            }
            return Ok(Some(StmtKind::For { target, source, body }));
        }

        Ok(None)
    }

    /// Explains why `for ... else` and `while ... else` are not used.
    fn no_loop_else<T>(&mut self, kind: &str) -> Parsed<T> {
        let span = self.step();
        let _ = self.block("`else`");
        let message = format!(
            "`{kind} ... else` is not used because `else` only runs when no `break` happens"
        );
        let wrong = Diagnostic::new(Wrong::Syntax, span, message);
        let wrong = wrong.or("return from a function when found", "return result");
        self.fail(wrong.or("or track it with a flag", "found = False"))
    }

    /// Reads the rest of an `if`, with every `elif` and `else`.
    fn branches(&mut self) -> Parsed<StmtKind> {
        let mut branches = vec![(self.condition()?, self.block("`if`")?)];
        while self.eat_word("elif") {
            branches.push((self.condition()?, self.block("`elif`")?));
        }

        let otherwise = match self.eat_word("else") {
            true => self.block("`else`")?,
            false => Vec::new(),
        };
        Ok(StmtKind::If { branches, otherwise })
    }

    /// Reads the names behind `for`.
    pub fn pattern(&mut self) -> Parsed<Pattern> {
        let first = self.pattern_part()?;
        if !self.is_mark(",") {
            return Ok(first);
        }

        let mut parts = vec![first];
        while self.eat_mark(",") {
            // Between brackets a comma may stand behind the last one.
            if self.is_mark(")") {
                break;
            }
            parts.push(self.pattern_part()?);
        }
        Ok(Pattern::Several(parts))
    }

    /// Reads a name, or several in brackets.
    fn pattern_part(&mut self) -> Parsed<Pattern> {
        if !self.eat_mark("(") {
            return Ok(Pattern::Name(self.name("each item")?));
        }

        let inner = self.pattern()?;
        self.need(")", "after the names")?;
        Ok(inner)
    }
}
