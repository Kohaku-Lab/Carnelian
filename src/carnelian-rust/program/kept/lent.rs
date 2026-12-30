//! What the result of a function has from others.

use crate::program::Expr;

/// A result that looks at what the function was given, instead of being a value of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lent {
    /// Whether it is a new list with such items, and not one such value.
    pub is_list: bool,
    /// Whether whoever calls the function chooses the type of what it looks at.
    pub is_open: bool,
    /// Whether it may look at `self`.
    pub me: bool,
    /// The places of the parameters that it may look at.
    pub params: Vec<usize>,
}

impl Lent {
    /// The values among those that a function is given that the result may look at.
    pub fn sources<'a>(&'a self, me: Option<&'a Expr>, args: &'a [Expr]) -> Vec<&'a Expr> {
        let me = me.filter(|_| self.me);
        me.into_iter().chain(self.params.iter().filter_map(|at| args.get(*at))).collect()
    }
}

/// How much of a result somebody else has too.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Keeps {
    /// All of it is new.
    #[default]
    Nothing,
    /// It is new, and something in it may not be.
    Inside,
    /// It may be something that the function was given.
    Itself,
}
