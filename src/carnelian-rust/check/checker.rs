//! What the check knows while it goes through a module.

use std::collections::{HashMap, HashSet};

use crate::check::nearest::nearest;
use crate::check::sharing::Owner;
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
    pub is_class: bool,
}

/// The names that are known, and what is wrong so far.
pub struct Checker {
    /// The functions and classes of the module.
    pub heads: HashMap<String, Head>,
    /// The names of the classes, which are known before their heads are.
    pub classes: HashSet<String>,
    /// The variables of the function that is being checked.
    pub vars: Vec<Variable>,
    /// Who holds what is in each of them.
    pub owners: Vec<Owner>,
    /// What each name means now: a variable, or a field of one.
    pub names: HashMap<String, Expr>,
    /// What that function has to give.
    pub gives: Type,
    pub found: Vec<Diagnostic>,
}

impl Checker {
    /// A check that knows nothing yet.
    pub fn new() -> Self {
        Self {
            heads: HashMap::new(),
            classes: HashSet::new(),
            vars: Vec::new(),
            owners: Vec::new(),
            names: HashMap::new(),
            gives: Type::None,
            found: Vec::new(),
        }
    }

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
}
