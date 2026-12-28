//! The lines of a function.

use crate::check::checker::{Checker, Local};
use crate::diagnostics::Kind;
use crate::program::{Expr, Stmt, StmtKind};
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
        let known = self.locals.get(&name.text).map(|local| local.ty.clone());
        let said = ty.map(|written| self.type_of(written));

        if let (Some(known), Some(said)) = (&known, &said) {
            if !known.takes(said) {
                let message = format!("`{}` is {known} already", name.text);
                self.wrong(Kind::Type, name.span, message);
            }
        }

        let wanted = known.or(said);
        let value = self.assigned(&name.text, wanted.as_ref(), value);
        let owner = self.owner(&name.text, &value);

        let ty = wanted.unwrap_or_else(|| value.ty.clone());
        self.locals.insert(name.text.clone(), Local { ty, owner });
        StmtKind::Assign { name: name.text.clone(), value }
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
