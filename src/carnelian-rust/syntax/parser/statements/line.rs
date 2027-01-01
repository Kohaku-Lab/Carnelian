//! One line, and what it gives a value.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::source::Span;
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Expr, ExprKind, Name, Op, Stmt, StmtKind};

impl Parser {
    /// Reads one line of a function, with the block that belongs to it.
    pub fn statement(&mut self) -> Parsed<Stmt> {
        let start = self.here().span;
        if self.misplaced_rust() {
            return Ok(Stmt { kind: StmtKind::Pass, span: start });
        }

        if self.starts_def() {
            let kind = StmtKind::Function(Box::new(self.inner_function()?));
            return Ok(Stmt { kind, span: start.to(self.behind()) });
        }

        if let Some(kind) = self.flow()? {
            return Ok(Stmt { kind, span: start.to(self.behind()) });
        }

        self.line()
    }

    /// Reads a line that no other lines belong to, or a `match` that gives a value.
    pub fn line(&mut self) -> Parsed<Stmt> {
        let start = self.here().span;
        let kind = self.simple()?;
        let span = start.to(self.behind());

        if !matches!(kind, StmtKind::Match { .. }) {
            self.end_line()?;
        }
        Ok(Stmt { kind, span })
    }

    /// Reads what a line without a block does, up to its end.
    fn simple(&mut self) -> Parsed<StmtKind> {
        if self.eat_word("pass") || self.eat_mark("...") {
            return Ok(StmtKind::Pass);
        }
        if self.eat_word("break") {
            return Ok(StmtKind::Break);
        }
        if self.eat_word("continue") {
            return Ok(StmtKind::Continue);
        }

        if self.eat_word("yield") {
            return self.yielded();
        }

        if self.eat_word("return") {
            if self.starts_match() {
                return self.case_values(|value| StmtKind::Return(Some(value)));
            }
            let value = match self.here().kind {
                Kind::Newline => None,
                _ => Some(self.values()?),
            };
            return Ok(StmtKind::Return(value));
        }

        if self.eat_word("raise") {
            if self.here().kind == Kind::Newline {
                let error = Expr { kind: ExprKind::None, span: self.behind() };
                return Ok(StmtKind::Raise { error, cause: None });
            }

            let error = self.value()?;
            let cause = self.eat_word("from").then(|| self.value()).transpose()?;
            return Ok(StmtKind::Raise { error, cause });
        }

        if self.eat_word("assert") {
            let condition = self.value()?;
            let message = match self.eat_mark(",") {
                true => Some(self.value()?),
                false => None,
            };
            return Ok(StmtKind::Assert { condition, message });
        }
        if self.eat_word("del") {
            return Ok(StmtKind::Delete(self.value()?));
        }

        self.assignment()
    }

    /// The item a producer gives at a pause.
    fn yielded(&mut self) -> Parsed<StmtKind> {
        if !self.eat_word("from") {
            return self.values().map(StmtKind::Yield);
        }
        let source = self.value()?;
        let span = source.span;
        let text = format!("yield.{}.item", span.start);
        let target = crate::syntax::tree::Pattern::Name(Name { text: text.clone(), span });
        let kind = StmtKind::Yield(Expr { kind: ExprKind::Name(text), span });
        let body = vec![Stmt { kind, span }];
        Ok(StmtKind::For { target, source, body })
    }

    /// Reads a value, or a place that gets one.
    fn assignment(&mut self) -> Parsed<StmtKind> {
        if self.has_starred_name() {
            return self.starred_assignment();
        }
        let target = self.values()?;

        if let Some(op) = Op::ALL.into_iter().find(|op| self.is_mark(op.update_mark())) {
            self.step();
            return Ok(StmtKind::Update { place: target, op, value: self.value()? });
        }
        if !self.is_mark("=") && !self.is_mark(":") {
            return Ok(StmtKind::Value(target));
        }

        match target.kind {
            ExprKind::Name(text) => self.named(Name { text, span: target.span }),
            ExprKind::Attribute { .. } | ExprKind::Index { .. } | ExprKind::Slice { .. } => {
                self.need("=", "before the value")?;
                if self.starts_match() {
                    return self
                        .case_values(|value| StmtKind::Put { place: target.clone(), value });
                }
                Ok(StmtKind::Put { place: target, value: self.values()? })
            }

            ExprKind::Tuple(_) => {
                self.need("=", "before the value")?;
                let places = target.leaves();
                if let Some(wrong) = places.iter().find(|one| !is_target(one)) {
                    return self.no_target(wrong.span);
                }
                Ok(StmtKind::Unpack { target, rest: None, value: self.values()? })
            }
            _ => self.no_target(target.span),
        }
    }

    /// Whether a comma-separated series of names includes a starred name.
    fn has_starred_name(&self) -> bool {
        let mut at = self.at + usize::from(self.is_mark("("));
        while let Some(token) = self.tokens.get(at) {
            if token.kind == Kind::Mark("*") {
                return true;
            }
            let comma = self.tokens.get(at + 1).is_some_and(|token| token.kind == Kind::Mark(","));
            if !matches!(token.kind, Kind::Word(_)) || !comma {
                return false;
            }
            at += 2;
        }
        false
    }

    /// Reads a flat list of names with one `*rest` among them.
    fn starred_assignment(&mut self) -> Parsed<StmtKind> {
        let start = self.here().span;
        let wrapped = self.eat_mark("(");
        let (mut parts, mut rest) = (Vec::new(), None);
        let mut comma = false;

        loop {
            if self.is_mark("*") {
                if rest.is_some() {
                    return self.fail_here("only one name can take the rest; leave out this `*`");
                }
                rest = Some(parts.len());
                self.step();
            }
            let name = self.name("a part of the value")?;
            parts.push(Expr { kind: ExprKind::Name(name.text), span: name.span });

            if !self.eat_mark(",") {
                break;
            }
            comma = true;
            if self.is_mark("=") || wrapped && self.is_mark(")") {
                break;
            }
        }
        if !comma {
            return self.fail_here("a starred name needs a comma; write `*rest, = xs`");
        }

        if wrapped {
            self.need(")", "after the names")?;
        }
        let target = Expr { kind: ExprKind::Tuple(parts), span: start.to(self.behind()) };
        self.need("=", "after the names")?;
        Ok(StmtKind::Unpack { target, rest, value: self.values()? })
    }

    /// Says that what stands at `span` cannot be given a value.
    fn no_target<T>(&mut self, span: Span) -> Parsed<T> {
        let message = "only a name, a field or an item can be given a value";
        self.fail(Diagnostic::new(Wrong::Syntax, span, message))
    }

    /// Reads the rest of `name: type = value`.
    fn named(&mut self, name: Name) -> Parsed<StmtKind> {
        let ty = if self.eat_mark(":") {
            let ty = self.whole_type()?;
            if self.here().kind == Kind::Newline {
                return Ok(StmtKind::Declare { name, ty });
            }
            Some(ty)
        } else {
            None
        };

        self.need("=", "before the value")?;
        if self.starts_match() {
            return self.case_values(|value| {
                let (name, ty) = (name.clone(), ty.clone());
                StmtKind::Assign { name, ty, value }
            });
        }
        let value: Expr = self.values()?;
        Ok(StmtKind::Assign { name, ty, value })
    }
}

/// Whether a value can be given to this.
fn is_target(one: &Expr) -> bool {
    matches!(
        one.kind,
        ExprKind::Name(_)
            | ExprKind::Attribute { .. }
            | ExprKind::Index { .. }
            | ExprKind::Slice { .. }
    )
}
