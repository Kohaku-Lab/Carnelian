//! A program whose names and types are settled: what the check gives and everything after it reads.

mod declarations;
mod statements;
mod values;

pub use crate::syntax::tree::Op;
pub use declarations::{Function, Param, Program};
pub use statements::{Stmt, StmtKind};
pub use values::{Expr, ExprKind};
