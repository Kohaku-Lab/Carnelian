//! What is known about the variables of a function before it is lowered.

mod names;
mod uses;
mod views;

pub use uses::every_value;

use std::collections::HashSet;

use crate::lower::plan::names::Names;
use crate::lower::plan::uses::Uses;
use crate::program::{Expr, Function, VarId};

/// Which variables change, which lists hold references, and what each variable is called.
#[derive(Default)]
pub struct Plan {
    /// Whether each variable changes after its first value.
    changes: Vec<bool>,
    /// The lists that hold references.
    views: HashSet<VarId>,
    names: Names,
    uses: Uses,
    /// Whether something looks into each variable.
    lent: Vec<bool>,
}

impl Plan {
    /// The plan for a function.
    pub fn new(function: &Function) -> Self {
        let uses = Uses::new(function);

        Plan {
            changes: function.vars.iter().map(|var| var.changes).collect(),
            views: views::views(function, &uses),
            names: Names::new(function),
            uses,
            lent: function.vars.iter().map(|var| var.is_lent).collect(),
        }
    }

    /// Whether a variable changes after its first value.
    pub fn changes(&self, var: VarId) -> bool {
        self.changes[var]
    }

    /// Whether a line gives a variable its value, and not a part of one.
    pub fn has_line(&self, var: VarId) -> bool {
        self.uses.assigned.contains_key(&var)
    }

    /// Whether something looks at a variable.
    pub fn is_used(&self, var: VarId) -> bool {
        self.uses.is_used(var)
    }

    /// Whether the list `var` holds references.
    pub fn is_view(&self, var: VarId) -> bool {
        self.views.contains(&var)
    }

    /// Whether nothing needs the variable `value` after this, so that it can be given away.
    pub fn is_last(&self, value: &Expr) -> bool {
        let is_seen = |root: VarId| self.uses.sources.contains(&root) && !self.views.is_empty();
        let is_lent = |root: VarId| self.lent[root];
        let has_other_use = value.root().is_some_and(|root| is_seen(root) || is_lent(root));
        self.uses.is_last(value) && !has_other_use
    }

    /// The name of a variable in Rust.
    pub fn rust(&self, var: VarId) -> String {
        self.names.of(var)
    }

    /// Gives a variable another name in Rust, and gives back the one it had.
    pub fn rename(&mut self, var: VarId, rust: String) -> String {
        self.names.rename(var, rust)
    }

    /// A name that begins with `wanted` and means nothing yet.
    pub fn free(&self, wanted: &str) -> String {
        self.names.free(wanted)
    }

    /// A name that begins with `wanted`, meant nothing yet, and is taken from now on.
    pub fn fresh(&mut self, wanted: &str) -> String {
        self.names.fresh(wanted)
    }

    /// Whether a value says the name `rust`, of a variable or a function.
    pub fn says(&self, value: &Expr, rust: &str) -> bool {
        self.names.says(value, rust)
    }
}
