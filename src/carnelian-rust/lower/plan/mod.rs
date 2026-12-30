//! What is known about the variables of a function before it is lowered.

mod ints;
mod last;
mod names;
mod told;
mod uses;
mod views;

pub use told::Origin;
pub use uses::{every_value, place};
pub use views::{can_borrow_hold, lent_roots};

use std::collections::HashSet;

use crate::lower::plan::ints::Ints;
use crate::lower::plan::names::Names;
use crate::lower::plan::told::Told;
use crate::lower::plan::uses::Uses;
use crate::lower::plan::views::Views;
use crate::program::{Expr, ExprKind, Function, Relink, VarId};

/// Which variables change, which lists hold references, and what each variable is called.
#[derive(Default)]
pub struct Plan {
    /// Whether each variable changes after its first value.
    changes: Vec<bool>,
    /// The lists that hold references.
    views: Views,
    names: Names,
    uses: Uses,
    /// Which ints have a type in Rust.
    pub ints: Ints,
    /// What a user is told about them.
    pub told: Told,
    /// Whether something looks into each variable.
    lent: Vec<bool>,
    ignored: HashSet<VarId>,
    /// Locals lowered as reborrowed mutable cursors (`&mut T`).
    pub cursors: HashSet<VarId>,
    /// In-place linked-list relinking loops lowered via `.take()`.
    pub relinks: Vec<Relink>,
    /// Those that are pointers to what others may have, too, and those of them that the line at hand changes.
    pub shared: HashSet<VarId>,
    pub changing: HashSet<VarId>,
    /// Those that have a thing itself, which goes on to the one place that it is for.
    pub own: HashSet<VarId>,
    /// Those that are names for what stands right inside of something else.
    pub parts: HashSet<VarId>,
    /// What is asked before the line at hand changes something with things right inside of it.
    pub asks: Option<Question>,
}

/// Asked before something moves: whether a name still stands for it.
#[derive(Clone, Debug)]
pub struct Question {
    /// The function of `carnelian_std::own::moving`.
    pub what: &'static str,
    /// What it is about, such as the place of an item.
    pub about: Vec<crate::lower::forms::Expr>,
    /// The file and the line that a stop names.
    pub line: String,
}

impl Plan {
    /// The plan for a function.
    pub fn new(function: &Function, consts: &HashSet<String>) -> Self {
        let uses = Uses::new(function);
        let ignored = function.vars.iter().enumerate().filter_map(|(id, var)| {
            (var.name == "_" && !uses.is_used(id) && !uses.has_rust).then_some(id)
        });

        Plan {
            changes: function.vars.iter().map(|var| var.changes).collect(),
            views: Views::new(function, &uses),
            names: Names::new(function, consts),
            ignored: ignored.collect(),
            uses,
            ints: Ints::new(function),

            told: Told::new(function),
            lent: function.vars.iter().map(|var| var.is_lent).collect(),
            cursors: function.cursors.clone(),
            relinks: function.relinks.clone(),
            ..Plan::default()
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

    /// Whether an assignment to `_` intentionally discards its result.
    pub fn discards(&self, var: VarId) -> bool {
        self.ignored.contains(&var)
    }

    /// Whether something looks at a variable.
    pub fn is_used(&self, var: VarId) -> bool {
        self.uses.is_used(var)
    }

    /// Whether the function contains a `rust:` block.
    pub fn has_rust(&self) -> bool {
        self.uses.has_rust
    }

    /// Whether the list `var` holds references.
    pub fn is_view(&self, var: VarId) -> bool {
        self.views.all.contains(&var)
    }

    /// Whether `list` is one that is filled with what the function lends.
    pub fn gathers(&self, list: &Expr) -> bool {
        matches!(list.kind, ExprKind::Local(var) if self.views.gathered.contains(&var))
    }

    /// Whether `var` is a reference to something that stays where it is.
    pub fn looks(&self, var: VarId) -> bool {
        self.views.looks.contains(&var)
    }

    /// Whether `var` only means what the function was given, or a part of that.
    pub fn is_part(&self, var: VarId) -> bool {
        self.views.parts.contains(&var)
    }

    /// Whether the list `var` holds pieces of a text.
    pub fn holds_pieces(&self, var: VarId) -> bool {
        self.views.pieces.contains(&var)
    }

    /// Whether nothing needs the variable `value` after this, so that it can be given away.
    pub fn is_last(&self, value: &Expr) -> bool {
        let has_others = self.views.all.len() > self.views.pieces.len();
        let is_seen = |root: VarId| {
            has_others && self.uses.sources.contains(&root) || self.views.texts.contains(&root)
        };
        let is_lent = |root: VarId| self.lent[root] || self.views.seen.contains(&root);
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
