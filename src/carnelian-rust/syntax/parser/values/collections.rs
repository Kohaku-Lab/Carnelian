//! Lists, and parts of them.

use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::tree::{Comprehension, Expr, ExprKind};

impl Parser {
    /// Reads `[a, b]` or `[a for name in source]`.
    pub fn list_value(&mut self) -> Parsed<Expr> {
        let start = self.step();
        let mut items = self.list("]", Self::value)?;

        let kind = match items.pop() {
            Some(element) if items.is_empty() && self.eat_word("for") => {
                self.comprehension(element)?
            }
            last => {
                items.extend(last);
                ExprKind::List(items)
            }
        };

        self.need("]", "after the list")?;
        Ok(Expr { kind, span: start.to(self.behind()) })
    }

    /// Reads a comprehension behind its `for`.
    fn comprehension(&mut self, element: Expr) -> Parsed<ExprKind> {
        let name = self.name("each item")?;

        if !self.eat_word("in") {
            return self.fail_here("`in` is missing after the name for each item");
        }
        let source = self.either()?;

        let mut conditions = Vec::new();
        while self.eat_word("if") {
            conditions.push(self.either()?);
        }
        if self.is_word("for") {
            return self.fail_here("a list is built from one `for` so far");
        }

        let comprehension = Comprehension { element, name, source, conditions };
        Ok(ExprKind::Comprehension(Box::new(comprehension)))
    }

    /// Reads what stands in the square brackets behind `of`, and the closing one.
    pub fn subscript(&mut self, of: Box<Expr>) -> Parsed<ExprKind> {
        let first = match self.is_mark(":") {
            true => None,
            false => Some(Box::new(self.value()?)),
        };

        let kind = match first {
            Some(at) if !self.is_mark(":") => ExprKind::Index { of, at },
            from => {
                self.step();
                let to = match self.is_mark("]") || self.is_mark(":") {
                    true => None,
                    false => Some(Box::new(self.value()?)),
                };
                ExprKind::Slice { of, from, to }
            }
        };

        if self.is_mark(":") {
            return self.fail_here("a slice has a start and an end, and no step yet");
        }
        self.need("]", "after the place in the list")?;
        Ok(kind)
    }
}
