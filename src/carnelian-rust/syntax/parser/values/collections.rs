//! Lists and dicts, and parts of them.

use crate::source::Span;
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::tree::{Comprehension, DictComprehension, Each, Expr, ExprKind};

impl Parser {
    /// Reads `[a, b]` or `[a for name in source]`.
    pub fn list_value(&mut self) -> Parsed<Expr> {
        let start = self.step();
        let mut items = self.list("]", Self::value)?;

        let kind = match items.pop() {
            Some(element) if items.is_empty() && self.is_word("for") => {
                ExprKind::Comprehension(Box::new(self.comprehension(element)?))
            }
            last => {
                items.extend(last);
                ExprKind::List(items)
            }
        };

        self.need("]", "after the list")?;
        Ok(Expr { kind, span: start.to(self.behind()) })
    }

    /// Reads `{key: value}` or `{key: value for target in source}`, or the same for a set.
    pub fn dict_value(&mut self) -> Parsed<Expr> {
        let start = self.step();
        if !self.is_mark("}") {
            let at = self.at;
            let first = self.value()?;
            if !self.is_mark(":") {
                return self.set_value(start, first);
            }
            self.at = at;
        }
        let mut entries = self.list("}", Self::entry)?;

        let kind = match entries.pop() {
            Some((key, value)) if entries.is_empty() && self.is_word("for") => {
                let each = self.each(1)?;
                ExprKind::DictComprehension(Box::new(DictComprehension { key, value, each }))
            }
            last => {
                entries.extend(last);
                ExprKind::Dict(entries)
            }
        };

        self.need("}", "after the dict")?;
        Ok(Expr { kind, span: start.to(self.behind()) })
    }

    /// Reads the rest of `{a, b}` or `{a for target in source}`, which began at `start`.
    fn set_value(&mut self, start: Span, first: Expr) -> Parsed<Expr> {
        let kind = if self.is_word("for") {
            ExprKind::SetComprehension(Box::new(self.comprehension(first)?))
        } else {
            let mut items = vec![first];
            if self.eat_mark(",") {
                items.extend(self.list("}", Self::value)?);
            }
            ExprKind::Set(items)
        };

        self.need("}", "after the set")?;
        Ok(Expr { kind, span: start.to(self.behind()) })
    }

    /// Reads `key: value`.
    fn entry(&mut self) -> Parsed<(Expr, Expr)> {
        let key = self.value()?;
        self.need(":", "between a key and its value")?;
        Ok((key, self.value()?))
    }

    /// Reads the rest of a comprehension, from its `for` on.
    pub fn comprehension(&mut self, element: Expr) -> Parsed<Comprehension> {
        Ok(Comprehension { element, each: self.each(1)? })
    }

    /// Reads `for target in source if condition`.
    fn each(&mut self, depth: usize) -> Parsed<Each> {
        if depth > 16 {
            return self.fail_here("more than 16 nested loops; put the inner ones in a function");
        }
        self.step();
        let target = self.pattern()?;

        if !self.eat_word("in") {
            return self.fail_here("`in` is missing after the name for each item");
        }
        let source = self.either()?;

        let mut conditions = Vec::new();
        while self.eat_word("if") {
            conditions.push(self.either()?);
        }

        let next = match self.is_word("for") {
            true => Some(Box::new(self.each(depth + 1)?)),
            false => None,
        };
        Ok(Each { target, source, conditions, next })
    }

    /// Reads what stands in the square brackets behind `of`, and the closing one.
    pub fn subscript(&mut self, of: Box<Expr>) -> Parsed<ExprKind> {
        let first = match self.is_mark(":") {
            true => None,
            false => Some(Box::new(self.values()?)),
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
