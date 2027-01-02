//! Functions that are values: `lambda`, a `def` in another one, and the name of a function.

mod callable;
mod calling;
mod inner;
mod key;
mod names;
mod new;
mod recursion;
mod stored;

use crate::program::{Expr, ExprKind};
use crate::types::Type;

/// The value where a type is open, so that even a small one is lent.
pub fn opened(value: Expr, is_open: bool, optional: bool) -> Expr {
    if !is_open || value.ty == Type::Broken {
        return value;
    }
    let (ty, span) = (value.ty.clone(), value.span);
    Expr { kind: ExprKind::Open { value: Box::new(value), optional }, ty, span }
}
pub use names::given_in;
pub use recursion::Recursive;
