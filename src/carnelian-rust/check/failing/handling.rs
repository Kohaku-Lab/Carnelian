//! What an `except` knows of the error that came, and what it can do with it.

use crate::check::checker::Checker;
use crate::check::sharing::{Node, Nodes, Site};
use crate::diagnostics::Kind;
use crate::program::{Role, StmtKind, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

/// The `part` of a site for an error that came.
const ERROR: usize = 15;

/// The error that the lines at hand are for.
pub struct Caught {
    /// What the program calls it.
    pub name: Option<String>,
    /// Which error it is, if it can only be one.
    pub error: Option<String>,
    /// How many `try` there were around these lines.
    pub tries: usize,
}

impl Checker {
    /// The caught object for a single named class or crate error, or text for an untyped handler.
    pub fn error_var(&mut self, handler: &tree::Handler) -> Option<(VarId, bool)> {
        let name = handler.name.as_ref()?;
        let own = match handler.errors.as_slice() {
            [only] if self.errors.contains(&self.full(&only.text)) => {
                Some(Type::Class(self.full(&only.text), Vec::new()))
            }
            [only] => self.taken_type(&only.text).and_then(|path| self.rust_type(path, Vec::new())),
            _ => None,
        };

        let is_text = own.is_none();
        let ty = own.unwrap_or(Type::Str);
        let var = self.variable(&name.text, ty.clone(), Role::Item, name.span);
        if !is_text {
            let node = Node::made(Site::new(name.span, ERROR), ty);
            self.plant(&node);
            self.state.heap.vars[var] = Nodes::from([node]);
        }
        self.name_var(name, var);
        Some((var, is_text))
    }

    /// `raise error from cause`, or `raise` alone in an `except`.
    pub fn raised_line(
        &mut self,
        error: &tree::Expr,
        cause: Option<&tree::Expr>,
        span: Span,
    ) -> StmtKind {
        if matches!(error.kind, tree::ExprKind::None) {
            return self.raised_again(span);
        }

        let (error, exit) = self.raising(error);
        let is_in_handler = self.caught.last().is_some_and(|one| one.tries == self.tries.len());

        let has_cause = match cause.map(|cause| &cause.kind) {
            None => is_in_handler,
            Some(tree::ExprKind::None) => false,
            Some(kind) => {
                let known = self.caught.last().and_then(|one| one.name.as_ref());
                let is_it = matches!(kind, tree::ExprKind::Name(name) if Some(name) == known);
                if !is_it || !is_in_handler {
                    let message = "only the error that an `except` is for can be the cause";
                    self.wrong(Kind::Error, cause.map_or(span, |cause| cause.span), message);
                }

                // It counts as the cause, so that nothing else is said about it.
                true
            }
        };

        StmtKind::Raise { error, has_cause, exit }
    }

    /// `raise`, which lets the same error go on.
    fn raised_again(&mut self, span: Span) -> StmtKind {
        let Some(caught) = self.caught.last() else {
            let message = "this says no error, and stands in no `except`".to_owned();
            self.wrong_type(span, message, "say which", "raise SomeError(...)".to_owned());
            return StmtKind::Pass;
        };

        let Some(error) = caught.error.clone().filter(|_| caught.tries == self.tries.len()) else {
            let message = "nobody knows which of several errors goes on here".to_owned();
            self.wrong_type(span, message, "write one for each", "except OneError:".to_owned());
            return StmtKind::Pass;
        };
        let exit = self.exit_for(std::slice::from_ref(&error), span);
        StmtKind::Again { error, exit }
    }
}
