//! The lines of a function.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Role, Stmt, StmtKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// The lines of a block.
    pub fn block(&mut self, lines: &[tree::Stmt]) -> Vec<Stmt> {
        lines.iter().map(|line| Stmt { kind: self.statement(line), span: line.span }).collect()
    }

    /// One line.
    fn statement(&mut self, line: &tree::Stmt) -> StmtKind {
        match &line.kind {
            tree::StmtKind::Pass => StmtKind::Pass,
            tree::StmtKind::Value(value) => StmtKind::Value(self.value(value)),
            tree::StmtKind::Return(value) => self.returned(value.as_ref(), line.span),
            tree::StmtKind::Raise(error) => StmtKind::Raise(self.raising(error)),
            tree::StmtKind::Assign { name, ty, value } => self.assign(name, ty.as_ref(), value),
        }
    }

    /// A `return`, which gives what the function promises.
    fn returned(&mut self, value: Option<&tree::Expr>, line: Span) -> StmtKind {
        let gives = self.gives.clone();
        let differs = |given: &Type| format!("the function gives {gives}, and this is {given}");

        let Some(value) = value else {
            if !gives.takes(&Type::None) {
                self.wrong(Kind::Type, line, differs(&Type::None));
            }
            return StmtKind::Return(None);
        };
        if gives != Type::None {
            return StmtKind::Return(Some(self.expected(value, &gives, differs)));
        }

        let value = self.value(value);
        let given = &value.ty;
        if !gives.takes(given) {
            let message = format!("this gives {given}, and the function gives nothing");
            let write = format!("-> {given}:");
            self.wrong_type(value.span, message, "say so in its first line", write);
        }
        StmtKind::Return(Some(value))
    }

    /// `name: ty = value`.
    fn assign(
        &mut self,
        name: &tree::Name,
        ty: Option<&tree::TypeName>,
        value: &tree::Expr,
    ) -> StmtKind {
        let before = self.names.get(&name.text).cloned();
        let known = before.as_ref().map(|before| before.ty.clone());
        let said = ty.map(|written| self.type_of(written));

        if let (Some(known), Some(said)) = (&known, &said) {
            if !known.takes(said) {
                let message = format!("`{}` is {known} already", name.text);
                self.wrong(Kind::Type, name.span, message);
            }
        }

        let wanted = known.or(said);
        let value = self.assigned(&name.text, wanted.as_ref(), value);
        if value.is_place() && !value.ty.is_plain() {
            return self.alias(name, value);
        }

        let ty = wanted.unwrap_or_else(|| value.ty.clone());
        self.set(name, ty, before, value)
    }

    /// Lets a name mean what `place` is. In Python they are one and the same, so no Rust is needed.
    fn alias(&mut self, name: &tree::Name, place: Expr) -> StmtKind {
        if let Some(root) = place.root() {
            self.vars[root].has_alias |= self.vars[root].name != name.text;
        }

        self.names.insert(name.text.clone(), place);
        StmtKind::Pass
    }

    /// Gives a name a value of its own. `before` is what the name means until then.
    fn set(&mut self, name: &tree::Name, ty: Type, before: Option<Expr>, value: Expr) -> StmtKind {
        let owner = self.owner(&value);
        let with = format!("`{}`", name.text);
        self.keep(&value, &with);

        // The variable of the name is used again, unless something else means it too.
        if let Some(Expr { kind: ExprKind::Local(var), .. }) = before {
            let variable = &self.vars[var];
            if variable.role == Role::Local && !variable.has_alias {
                self.owners[var] = owner;
                return StmtKind::Set { var, value, is_first: false };
            }
        }

        let var = self.variable(&name.text, ty, Role::Local, owner);
        self.name_var(&name.text, var, name.span);
        StmtKind::Set { var, value, is_first: true }
    }

    /// The value a name gets. `wanted` is the type of the name, if it has one already.
    fn assigned(&mut self, name: &str, wanted: Option<&Type>, value: &tree::Expr) -> Expr {
        let Some(wanted) = wanted else {
            let value = self.value(value);
            if value.ty == Type::None {
                let message = format!("this gives nothing, and `{name}` needs a value");
                self.wrong(Kind::Type, value.span, message);
            }
            return value;
        };

        self.expected(value, wanted, |given| format!("`{name}` is {wanted}, and this is {given}"))
    }
}
