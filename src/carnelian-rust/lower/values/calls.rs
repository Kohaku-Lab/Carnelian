//! Calls of functions, classes and methods.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper};
use crate::lower::names::{name, type_name};
use crate::lower::values::Rep;
use crate::program;
use crate::source::Span;
use crate::types::builtins::{Function, Method};
use crate::types::Type;

impl Lowerer<'_> {
    /// `function(args)`.
    pub fn call(&mut self, function: &str, args: &[program::Expr]) -> Expr {
        let args = args.iter().map(|one| self.read(one)).collect();
        Expr::Call { function: name(function), args }
    }

    /// `class(args)`.
    pub fn make(&mut self, class: &str, args: &[program::Expr]) -> Expr {
        let args = args.iter().map(|one| self.owned(one)).collect();
        Expr::Call { function: format!("{}::new", type_name(class)), args }
    }

    /// A function of the language.
    pub fn builtin(&mut self, function: Function, args: &[program::Expr], span: Span) -> Expr {
        let first = &args[0];

        match (function, &first.ty) {
            (Function::Len, _) => self.len(first),
            (Function::Int, Type::Int) | (Function::Float, Type::Float) => self.plain(first),
            (Function::Int, Type::Bool) => {
                Expr::Cast { value: Box::new(self.plain(first)), ty: "i64" }
            }
            (Function::Int, Type::Float) => {
                let args = vec![self.plain(first), self.line(span)];
                self.help(Helper::Whole, args)
            }

            (Function::Int, _) => self.with_text(Helper::ParseInt, args),
            (Function::Float, Type::Str) => self.with_text(Helper::ParseFloat, args),
            (Function::Float, Type::Bool) => {
                let int = Expr::Cast { value: Box::new(self.plain(first)), ty: "i64" };
                Expr::Cast { value: Box::new(int), ty: "f64" }
            }
            (Function::Float, _) => self.float_of(first),

            (Function::ReadText, _) => self.with_text(Helper::ReadText, args),
            (Function::WriteText, _) => self.with_text(Helper::WriteText, args),
        }
    }

    /// A call of a helper that reads texts.
    fn with_text(&mut self, helper: Helper, args: &[program::Expr]) -> Expr {
        let args = args.iter().map(|one| self.read(one)).collect();
        self.help(helper, args)
    }

    /// `len(of)`.
    fn len(&mut self, of: &program::Expr) -> Expr {
        let list = self.plain(of);

        let count = match of.ty {
            Type::Str => list.method("chars", vec![]).method("count", vec![]),
            _ => list.method("len", vec![]),
        };
        Expr::Cast { value: Box::new(count), ty: "i64" }
    }

    /// A method of the language.
    pub fn method(
        &mut self,
        method: Method,
        of: &program::Expr,
        _args: &[program::Expr],
    ) -> (Expr, Rep) {
        match method {
            Method::Strip => {
                let of = self.read(of);
                (self.help(Helper::Strip, vec![of]), Rep::Slice)
            }
            Method::Sort => unreachable!("a sort has a form of its own"),
        }
    }
}
