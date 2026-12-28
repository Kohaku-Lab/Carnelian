//! What the check knows while it goes through a module.

use std::collections::{HashMap, HashSet};

use crate::check::nearest::nearest;
use crate::check::sharing::Owner;
use crate::check::values::Frame;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, ExprKind, Param, Role, VarId, Variable};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

/// What a function takes and gives, or what a class holds.
#[derive(Clone)]
pub struct Head {
    pub params: Vec<Param>,
    /// The parameters as they were written.
    pub written: Vec<String>,
    /// For a class, the class itself.
    pub gives: Type,
    /// The names of the errors it may raise.
    pub raises: Vec<String>,
    pub is_class: bool,
    /// Whether it is a class that can be raised.
    pub is_error: bool,
}

/// The names that are known, and what is wrong so far.
#[derive(Default)]
pub struct Checker {
    /// The functions and classes of the module.
    pub heads: HashMap<String, Head>,
    /// The names of the classes, which are known before their heads are.
    pub classes: HashSet<String>,
    /// Those of them that are errors.
    pub errors: HashSet<String>,
    /// The variables of the function that is being checked.
    pub vars: Vec<Variable>,
    /// Who holds what is in each of them.
    pub owners: Vec<Owner>,
    /// What each name means now: a variable, or a field of one.
    pub names: HashMap<String, Expr>,
    /// What that function has to give.
    pub gives: Type,
    /// The errors it may raise.
    pub raises: Vec<String>,
    /// What `or raise` and `or stop` around the value at hand say, from the outside in.
    pub rescues: Vec<Frame>,
    /// Whether the next object that is made stands behind a `raise`.
    pub is_raising: bool,
    pub found: Vec<Diagnostic>,
}

impl Checker {
    /// Adds a variable to the function.
    pub fn variable(&mut self, name: &str, ty: Type, role: Role, owner: Owner) -> VarId {
        self.vars.push(Variable::new(name, ty, role));
        self.owners.push(owner);
        self.vars.len() - 1
    }

    /// Lets a name mean a variable.
    pub fn name_var(&mut self, name: &str, var: VarId, span: Span) {
        self.names.insert(name.to_owned(), self.local(var, span));
    }

    /// The value of a variable.
    pub fn local(&self, var: VarId, span: Span) -> Expr {
        Expr { kind: ExprKind::Local(var), ty: self.vars[var].ty.clone(), span }
    }

    /// Runs `inside` where `name` means an item of what `source` is, which is over after it.
    pub fn with_item<T>(
        &mut self,
        name: &tree::Name,
        ty: Type,
        source: &Expr,
        inside: impl FnOnce(&mut Self) -> T,
    ) -> (VarId, T) {
        let item = self.variable(&name.text, ty, Role::Item(source.root()), Owner::of_an_item());
        let before = self.names.insert(name.text.clone(), self.local(item, name.span));
        let result = inside(self);

        match before {
            Some(before) => self.names.insert(name.text.clone(), before),
            None => self.names.remove(&name.text),
        };
        (item, result)
    }

    /// Notes a mistake without a repair.
    pub fn wrong(&mut self, kind: Kind, span: Span, message: impl Into<String>) {
        self.found.push(Diagnostic::new(kind, span, message));
    }

    /// Notes a type mistake with a repair.
    pub fn wrong_type(&mut self, span: Span, message: String, means: &str, write: String) {
        self.found.push(Diagnostic::new(Kind::Type, span, message).or(means, write));
    }

    /// Notes that a name is not there, and offers the nearest of `known`.
    pub fn unknown<'a>(
        &mut self,
        span: Span,
        message: String,
        name: &str,
        known: impl Iterator<Item = &'a str>,
    ) {
        let wrong = Diagnostic::new(Kind::Name, span, message);

        self.found.push(match nearest(name, known) {
            Some(near) => wrong.or("the nearest name", near),
            None => wrong,
        });
    }
    /// A value that is worked out once and then used by `body`. A variable is there already.
    pub fn held(
        &mut self,
        name: &str,
        value: Expr,
        body: impl FnOnce(&mut Self, Expr) -> Expr,
    ) -> (ExprKind, Type) {
        let is_there = matches!(value.kind, ExprKind::Local(_) | ExprKind::Int(_));
        if is_there {
            let body = body(self, value);
            return (body.kind, body.ty);
        }

        let (ty, span) = (value.ty.clone(), value.span);
        let owner = self.owner(&value);
        let var = self.variable(name, ty, Role::Waiting, owner);

        let local = self.local(var, span);
        let body = body(self, local);
        let ty = body.ty.clone();
        (ExprKind::Hold { var, value: Box::new(value), body: Box::new(body) }, ty)
    }
}
