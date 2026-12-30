//! The variables of a function.

use crate::program::{Expr, Mode};
use crate::source::Span;
use crate::types::Type;

/// How a relinking loop attaches the current node into accumulator variable(s).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RelinkStep {
    /// Unconditional 4-step tail: `rest = p.f; p.f = acc; acc = p; p = rest`.
    Always { acc: VarId },
    /// Conditional 3-step tail: `rest = p.f; if cond: ... else: ...; p = rest`.
    Branch { then_acc: Option<VarId>, else_acc: Option<VarId> },
}

/// An in-place linked-list relinking loop (`while place is not None: ...`) lowered via `.take()`.
#[derive(Clone, Debug)]
pub struct Relink {
    /// Span of the `while` statement.
    pub loop_span: Span,
    /// Local initialized by taking ownership from a mutable field before the loop (`at = self.head`).
    pub take_var: Option<VarId>,
    /// Self-boxed field name being reversed (e.g. `"next"`).
    pub field: String,
    /// Variable holding the saved remainder (`after` / `rest`).
    pub rest: VarId,
    /// How the current node is attached (unconditionally or inside an `if` / `else`).
    pub step: RelinkStep,
}

/// Which variable of a function. `self` comes first, then the parameters in their order.
pub type VarId = usize;

/// Something in a function that holds a value. Several names can mean the same one.
#[derive(Clone, Debug)]
pub struct Variable {
    /// The name it was made for.
    pub name: String,
    pub ty: Type,
    pub role: Role,
    /// Where its name stands.
    pub site: usize,
    /// Whether another name means it, or a part of it, too.
    pub has_alias: bool,
    /// Whether it changes after its first value.
    pub changes: bool,
    /// The variables that its value looks into. It cannot outlive them.
    pub looks_into: Vec<VarId>,
    /// Whether this function value has to own the names it captures.
    pub stored: bool,
    /// Whether something looks into it, so that it stays where it is.
    pub is_lent: bool,
    /// Whether it is a parameter that is a `view`.
    pub is_view: bool,
    /// For an item, what it is an item of, if that has a name.
    pub from: Option<Expr>,
}

/// What a variable is there for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// `self`.
    Me(Mode),
    Param(Mode),
    /// A name that was given a value.
    Local,
    /// Something that is gone through one by one.
    Item,
    /// A value that waits to be used once.
    Waiting,
}

impl Variable {
    /// A variable with one name, which stands at `site`.
    pub fn new(name: &str, ty: Type, role: Role, site: usize) -> Self {
        Self {
            name: name.to_owned(),
            ty,
            role,
            site,

            has_alias: false,
            changes: false,
            looks_into: Vec::new(),
            stored: false,
            is_lent: false,
            is_view: false,
            from: None,
        }
    }
}
