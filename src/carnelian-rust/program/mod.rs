//! A program whose names and types are settled: what the check gives and everything after it reads.

mod cases;
mod crates;
mod declarations;
mod kept;
mod places;
mod statements;
mod values;
mod variables;
mod walk;

use std::sync::Arc;

use crate::source::{SourceFile, Span};

pub use crate::syntax::tree::{Comparison, Logic, Mode, Op, Passing};
pub use cases::{Arm, Case};
pub use crates::{FileCall, RustCall, RustName};
pub use declarations::{
    is_public, Added, Class, Const, Default, Enum, Function, Keeps, Lent, Library, Param, Program,
    Says, Trait, Variant,
};
pub use kept::Kept;
pub use statements::{Handler, Stmt, StmtKind, Try};
pub use values::{
    Closure, Comprehension, DictComprehension, Each, Exit, Expr, ExprKind, Failing, Key, Piece,
    Rescue, Slot, Sort, Source, Spec, Test,
};
pub use variables::{Role, VarId, Variable};

/// A range of shifted spans copied from an ancestor class in another file.
#[derive(Clone, Debug)]
pub struct CopiedSpan {
    /// Start of the shifted span range in this program.
    pub offset: usize,
    /// Length of the original source file text.
    pub len: usize,
    /// The source file the ancestor class was written in.
    pub source: Arc<SourceFile>,
    /// The span of the subclass name in the inheriting file.
    pub class_span: Span,
}

impl CopiedSpan {
    /// Resolves a shifted span back to its original source file and span, if it falls in this range.
    pub fn resolve(&self, span: Span) -> Option<(&SourceFile, Span)> {
        let start = span.start.checked_sub(self.offset)?;
        let end = span.end.checked_sub(self.offset)?;
        (end <= self.len).then(|| (self.source.as_ref(), Span::new(start, end)))
    }
}
