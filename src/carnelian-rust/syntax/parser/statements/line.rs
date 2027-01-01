//! One line of a function and where a value goes.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::source::Span;
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Expr, ExprKind, Name, Op, Stmt, StmtKind, Target};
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

    /// An empty statement or a placeholder in a class body.
    pub fn eat_pass(&mut self) -> bool {
        self.eat_word("pass") || self.eat_mark("...")
    }

    /// Reads what a line without a block does, up to its end.
    fn simple(&mut self) -> Parsed<StmtKind> {
        if self.eat_pass() {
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
            return self.deletion();
        }

        self.assignment()
    }

    /// Reads the value behind `return`, or a `return match`.
    fn returned(&mut self) -> Parsed<StmtKind> {
        if self.starts_match() {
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
            return Ok(StmtKind::Raise { error: None, cause: None });
        }

        let error = Some(self.value()?);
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
        if self.here().kind == Kind::Newline {
            let message = "`yield` needs a value to give out";
            let wrong = Diagnostic::new(Wrong::Syntax, self.behind(), message);
            return self.fail(wrong.or("give a value", "yield value"));
        }
        if !self.eat_word("from") {
            return self.values().map(StmtKind::Yield);
        }

        let source = self.value()?;
        let span = source.span;
        let text = format!("yield.{}.item", span.start);
        let target = Target::Name(Name { text: text.clone(), span });
        let kind = StmtKind::Yield(Expr { kind: ExprKind::Name(text), span });
        let body = vec![Stmt { kind, span }];
        Ok(StmtKind::For { target, source, body })
    }

    /// Reads a value, or a place that gets one.
    fn assignment(&mut self) -> Parsed<StmtKind> {
        if !self.has_assignment() {
            let place = self.values()?;
            if let Some(op) = Op::ALL.into_iter().find(|op| self.is_mark(op.update_mark())) {
                self.step();
                let place = self.target_leaf(place)?.place();
                return Ok(StmtKind::Update { place, op, value: self.value()? });
            }
            return Ok(StmtKind::Value(place));
        }

        let target = self.pattern()?;
        if self.eat_mark(":") {
            return self.typed_assignment(target);
        }

        if self.is_mark("@")
            && self.tokens.get(self.at + 1).is_some_and(|one| one.kind == Kind::Mark("="))
        {
            let message = "`@=` is not supported yet";
            let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
            return self.fail(wrong.or("call a method instead", "a = a.matmul(b)"));
        }

        self.need("=", "before the value")?;
        if self.starts_match() {
            return self.case_values(|value| target.clone().assign(value));
        }
        if !self.has_assignment() {
            return Ok(target.assign(self.values()?));
        }

        let mut targets = vec![target];
        while self.has_assignment() {
            targets.push(self.pattern()?);
            self.need("=", "before the value")?;
        }
        Ok(StmtKind::Chain { targets, value: self.values()? })
    }

    /// Reads the type and value behind `name: type = value`.
    fn typed_assignment(&mut self, target: Target) -> Parsed<StmtKind> {
        let Target::Name(name) = target else {
            return match target {
                Target::Place(place) => self.no_typed_place(&place),
                _ => self.no_target(target.span()),
            };
        };

        let ty = self.whole_type()?;
        if self.here().kind == Kind::Newline {
            return Ok(StmtKind::Declare { name, ty });
        }
        let ty = Some(ty);
        self.need("=", "before the value")?;

        if self.starts_match() {
            return self.case_values(|value| StmtKind::Assign {
                name: name.clone(),
                ty: ty.clone(),
                value,
            });
        }
        Ok(StmtKind::Assign { name, ty, value: self.values()? })
    }

    /// Says that a field or item gets its type from its class or collection, not on an assignment.
    pub fn no_typed_place<T>(&mut self, place: &Expr) -> Parsed<T> {
        let message = "a field's type belongs in its `class`, not on an assignment";
        let wrong = Diagnostic::new(Wrong::Syntax, self.behind(), message);
        self.fail(wrong.or("assign without the type", format!("{} = ...", write_value(place))))
    }

    /// Says that what stands at `span` cannot be given a value.
    pub(super) fn no_target<T>(&mut self, span: Span) -> Parsed<T> {
        let message = "only a name, a field or an item can be given a value";
        self.fail(Diagnostic::new(Wrong::Syntax, span, message))
    }
}
