//! Functions, classes and methods of the program.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Stmt};
use crate::lower::names::{method_name, name, path, type_name};
use crate::program;

impl Lowerer<'_> {
    /// `function(args)`.
    pub fn call(&mut self, function: &str, args: &[program::Expr]) -> Expr {
        let (lines, args) = self.arguments(None, args);
        block(lines, Expr::Call { function: path(function, name), args })
    }

    /// `of.method(args)`.
    pub fn call_method(
        &mut self,
        method: &str,
        of: &program::Expr,
        changes: bool,
        args: &[program::Expr],
    ) -> Expr {
        let (lines, args) = self.arguments(changes.then_some(of), args);
        let of = match changes {
            true => self.place(of).expr,
            false => self.plain(of),
        };
        block(lines, of.method(&method_name(method), args))
    }

    /// `class(args)`.
    pub fn make(&mut self, class: &str, args: &[program::Expr]) -> Expr {
        let args = args.iter().map(|one| self.owned(one)).collect();
        Expr::Call { function: format!("{}::new", type_name(class)), args }
    }
}

/// `{ lines value }`, or the value alone.
pub fn block(body: Vec<Stmt>, value: Expr) -> Expr {
    match body.is_empty() {
        true => value,
        false => Expr::Block { body, value: Box::new(value) },
    }
}
