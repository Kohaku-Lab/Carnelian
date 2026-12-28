//! How a value is held.

use crate::lower::forms::Expr;
use crate::types::Type;

/// What the Rust of a value gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rep {
    /// A small value that is copied freely.
    Plain,
    /// Something new that nobody else has.
    New,
    /// Something that belongs to a name or to an object.
    Place,
    /// `&String`, `&Vec<T>` or a reference to an object.
    Ref,
    /// `&str` or `&[T]`.
    Slice,
}

/// The Rust of a value, and how it is held.
#[derive(Clone, Debug)]
pub struct Lowered {
    pub expr: Expr,
    pub rep: Rep,
}

impl Lowered {
    /// A value and how it is held.
    pub fn new(expr: Expr, rep: Rep) -> Self {
        Self { expr, rep }
    }

    /// The value as one that can be kept. `ty` is its type.
    pub fn owned(self, ty: &Type) -> Expr {
        match (self.rep, ty) {
            (Rep::Plain | Rep::New, _) => self.expr,
            (Rep::Place | Rep::Ref, _) => self.expr.method("clone", vec![]),
            (Rep::Slice, Type::List(_)) => self.expr.method("to_vec", vec![]),
            (Rep::Slice, _) => self.expr.method("to_owned", vec![]),
        }
    }

    /// The value as one that is only looked at.
    pub fn read(self) -> Expr {
        match self.rep {
            Rep::New | Rep::Place => self.expr.borrow(),
            Rep::Plain | Rep::Ref | Rep::Slice => self.expr,
        }
    }
}
