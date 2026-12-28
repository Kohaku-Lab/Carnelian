//! The variables of a function.

use crate::types::Type;

/// Which variable of a function. The parameters come first, in their order.
pub type VarId = usize;

/// Something in a function that holds a value. Several names can mean the same one.
#[derive(Clone, Debug)]
pub struct Variable {
    /// The name it was made for.
    pub name: String,
    pub ty: Type,
    pub role: Role,
    /// Whether another name means it, or a part of it, too.
    pub has_alias: bool,
}

/// What a variable is there for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Param,
    /// A name that was given a value.
    Local,
    /// An item of a list that is gone through, and the variable that list belongs to.
    Item(Option<VarId>),
    /// A value that waits to be used once.
    Waiting,
}

impl Variable {
    /// A variable with one name.
    pub fn new(name: &str, ty: Type, role: Role) -> Self {
        Self { name: name.to_owned(), ty, role, has_alias: false }
    }
}
