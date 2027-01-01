//! Lists and dicts, and parts of them.

use crate::source::Span;
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Comprehension, DictComprehension, Each, Expr, ExprKind};

impl Parser {
    /// Reads `[a, b]` or `[a for name in source]`.
    pub fn list_value(&mut self) -> Parsed<Expr> {
        let start = self.step();
        let mut items = self.list("]", Self::list_item)?;

        let kind = if items.iter().any(|(star, _)| *star) {
            if self.is_word("for") {
                return self
                    .fail_here("a comprehension needs one item before `for`; leave out `*`");
            }

            let parts = items.into_iter().map(|(star, item)| {
                let span = item.span;
                let part =
                    if star { item } else { Expr { kind: ExprKind::List(vec![item]), span } };
                (star, part)
            });

            ExprKind::Expanded { dict: false, parts: parts.collect() }
        } else if items.len() == 1 && self.starts_async_for() {
            return self.fail_here("`async for` in comprehensions is not supported yet");
        } else if items.len() == 1 && (self.is_word("for") || self.is_word("together")) {
            let element = items.remove(0).1;
            let together = self.eat_word("together");
            let mut list = self.comprehension(element)?;
            list.together = together;
            ExprKind::Comprehension(Box::new(list))
        } else {
            ExprKind::List(items.into_iter().map(|(_, one)| one).collect())
        };

        self.need("]", "after the list")?;
        Ok(Expr { kind, span: start.to(self.behind()) })
    }

    /// Reads one list item or `*items`.
    fn list_item(&mut self) -> Parsed<(bool, Expr)> {
        Ok((self.eat_mark("*"), self.value()?))
    }

    /// Reads `{key: value}` or `{key: value for target in source}`, or the same for a set.
    pub fn dict_value(&mut self) -> Parsed<Expr> {
        let start = self.step();
        if !self.is_mark("}") && !self.is_mark("**") {
            let at = self.at;
            let first = self.spread_item()?;
            if !self.is_mark(":") {
                return self.set_value(start, first);
            }
            self.at = at;
        }

        let entries = self.list("}", Self::entry)?;
        if entries.iter().any(|(key, _)| key.is_none()) {
            if self.is_word("for") {
                return self
                    .fail_here("a dict comprehension needs `key: value` before `for`, not `**`");
            }

            let parts = entries.into_iter().map(|(key, value)| match key {
                None => (true, value),
                Some(key) => {
                    let span = key.span.to(value.span);
                    let kind = ExprKind::Dict(vec![(key, value)]);
                    (false, Expr { kind, span })
                }
            });

            self.need("}", "after the dict")?;
            let kind = ExprKind::Expanded { dict: true, parts: parts.collect() };
            return Ok(Expr { kind, span: start.to(self.behind()) });
        }

        let mut entries: Vec<_> =
            entries.into_iter().filter_map(|(key, value)| key.map(|key| (key, value))).collect();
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
            if matches!(first.kind, ExprKind::Unpacked { .. }) {
                return self
                    .fail_here("a comprehension needs one item before `for`; leave out `*`");
            }

            ExprKind::SetComprehension(Box::new(self.comprehension(first)?))
        } else {
            let mut items = vec![first];
            if self.eat_mark(",") {
                items.extend(self.list("}", Self::spread_item)?);
            }
            ExprKind::Set(items)
        };

        self.need("}", "after the set")?;
        Ok(Expr { kind, span: start.to(self.behind()) })
    }

    /// Reads `key: value`.
    fn entry(&mut self) -> Parsed<(Option<Expr>, Expr)> {
        if self.eat_mark("**") {
            return Ok((None, self.value()?));
        }
        let key = self.value()?;
        self.need(":", "between a key and its value")?;
        Ok((Some(key), self.value()?))
    }

    /// Reads the rest of a comprehension, from its `for` on.
    pub fn comprehension(&mut self, element: Expr) -> Parsed<Comprehension> {
        Ok(Comprehension { together: false, element, each: self.each(1)? })
    }

    /// Whether `async for` starts here inside a comprehension.
    fn starts_async_for(&self) -> bool {
        self.is_word("async")
            && self
                .tokens
                .get(self.at + 1)
                .is_some_and(|one| one.kind == Kind::Word("for".to_owned()))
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
        let source = self.handled(false)?;

        let mut conditions = Vec::new();
        while self.eat_word("if") {
            conditions.push(self.handled(false)?);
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

                let step = match self.eat_mark(":") {
                    true if !self.is_mark("]") => Some(Box::new(self.value()?)),
                    _ => None,
                };
                ExprKind::Slice { of, from, to, step }
            }
        };

        self.need("]", "after the place in the list")?;
        Ok(kind)
    }
}
