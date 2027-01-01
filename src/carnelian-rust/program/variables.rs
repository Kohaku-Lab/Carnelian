//! The variables of a function.

use crate::program::{Expr, Mode};
use crate::types::Type;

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
    /// A local recursive function used only in calls of its named body.
    pub direct: bool,
    /// Whether something looks into it, so that it stays where it is.
    pub is_lent: bool,
    /// Whether it is a parameter that is a `view`.
    pub is_view: bool,
    /// Whether this name only has the contents of a view, without the object's identity.
    pub content_only: bool,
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
            direct: false,
            is_lent: false,
            is_view: false,
            content_only: false,
            from: None,
        }
    }
}
