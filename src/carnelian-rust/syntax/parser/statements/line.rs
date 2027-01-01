//! One line, and what it gives a value.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::source::Span;
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Expr, ExprKind, Name, Op, Stmt, StmtKind};
use crate::syntax::write_value;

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
        if self.eat_word("pass") {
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
            return self.returned();
        }
        if self.eat_word("raise") {
            return self.raised();
        }

        if self.eat_word("assert") {
            let condition = self.value()?;
            let message = match self.eat_mark(",") {
                true => Some(self.value()?),
                false => None,
            };
            return Ok(StmtKind::Assert { condition, message });
        }

        if let Some(err) = self.unsupported_statement() {
            return err;
        }
        if self.eat_word("del") {
            return Ok(StmtKind::Delete(self.value()?));
        }

        self.assignment()
    }

    /// Reads the value behind `return`, or a `return match`.
    fn returned(&mut self) -> Parsed<StmtKind> {
        if self.is_word("match") {
            return self.case_values(|value| StmtKind::Return(Some(value)));
        }
        let value = match self.here().kind {
            Kind::Newline => None,
            _ => Some(self.values()?),
        };
        Ok(StmtKind::Return(value))
    }

    /// Reads the error and optional `from` cause behind `raise`.
    fn raised(&mut self) -> Parsed<StmtKind> {
        if self.here().kind == Kind::Newline {
            let error = Expr { kind: ExprKind::None, span: self.behind() };
            return Ok(StmtKind::Raise { error, cause: None });
        }

        let error = self.value()?;
        let cause = self.eat_word("from").then(|| self.value()).transpose()?;
        Ok(StmtKind::Raise { error, cause })
    }

    /// Reports statement keywords that are either kept out or not implemented yet.
    fn unsupported_statement(&mut self) -> Option<Parsed<StmtKind>> {
        let span = self.here().span;
        let refuse = |p: &mut Self, msg: &str, hint: &str, write: &str| {
            Some(p.fail(Diagnostic::new(Wrong::Syntax, span, msg).or(hint, write)))
        };

        if self.is_word("global") {
            let msg = "changing a `global` variable hides state changes outside the function";
            return refuse(self, msg, "return the new value or pass an object", "return count + 1");
        }
        if self.is_word("nonlocal") {
            let msg = "`nonlocal` is not supported yet";
            return refuse(self, msg, "keep changing state in a list or object", "count = [0]");
        }

        if self.is_word("class") || self.is_word("struct") {
            let msg = "defining a class inside a function is not supported yet";
            return refuse(self, msg, "move it to the top of the file", "class Name:");
        }

        let next = |far: usize| self.tokens.get(self.at + far).map(|one| &one.kind);
        let is_alias = self.is_word("type")
            && matches!(next(1), Some(Kind::Word(_)))
            && matches!(next(2), Some(Kind::Mark("=" | "[")));
        if is_alias {
            let msg = "defining a `type` alias inside a function is not supported yet";
            return refuse(self, msg, "move it to the top of the file", "type Name = int");
        }
        None
    }

    /// The item a producer gives at a pause.
    fn yielded(&mut self) -> Parsed<StmtKind> {
        if self.is_word("from") {
            return self.fail_here("use `for x in xs: yield x` instead of `yield from xs`");
        }
        if self.here().kind == Kind::Newline {
            let message = "`yield` needs a value to give out";
            let wrong = Diagnostic::new(Wrong::Syntax, self.behind(), message);
            return self.fail(wrong.or("give a value", "yield value"));
        }
        self.values().map(StmtKind::Yield)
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

        if self.is_mark("@")
            && self.tokens.get(self.at + 1).is_some_and(|one| one.kind == Kind::Mark("="))
        {
            let message = "`@=` is not supported yet";
            let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
            return self.fail(wrong.or("call a method instead", "a = a.matmul(b)"));
        }

        if !self.is_mark("=") && !self.is_mark(":") {
            return Ok(StmtKind::Value(target));
        }

        match target.kind {
            ExprKind::Name(text) => self.named(Name { text, span: target.span }),

            ExprKind::Attribute { .. } | ExprKind::Index { .. } | ExprKind::Slice { .. } => {
                if self.is_mark(":") {
                    return self.no_typed_place(&target);
                }
                self.need("=", "before the value")?;

                if self.is_word("match") {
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

    /// Says that a field or item gets its type from its class or collection, not on an assignment.
    pub fn no_typed_place<T>(&mut self, place: &Expr) -> Parsed<T> {
        let message = "a field's type belongs in its `class`, not on an assignment";
        let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
        self.fail(wrong.or("assign without the type", format!("{} = ...", write_value(place))))
    }

    /// Says that what stands at `span` cannot be given a value.
    fn no_target<T>(&mut self, span: Span) -> Parsed<T> {
        let message = "only a name, a field or an item can be given a value";
        self.fail(Diagnostic::new(Wrong::Syntax, span, message))
    }

    /// Reads the rest of `name: type = value`.
    fn named(&mut self, name: Name) -> Parsed<StmtKind> {
        let ty = match self.eat_mark(":") {
            true => Some(self.whole_type()?),
            false => None,
        };

        self.need("=", "before the value")?;
        if self.is_word("match") {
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
