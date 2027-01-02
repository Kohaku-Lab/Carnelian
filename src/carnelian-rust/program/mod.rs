//! A program whose names and types are settled: what the check gives and everything after it reads.

mod buffers;
mod cases;
mod crates;
mod declarations;
mod detaching;
mod kept;
mod places;
mod statements;
mod values;
mod variables;
mod walk;

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::source::{SourceFile, Span};

pub use crate::syntax::tree::{Comparison, Logic, MethodKind, Mode, Op, Passing};
pub use buffers::{Access as BufferAccess, Buffers};
pub use cases::{Arm, Case};
pub use crates::{FileCall, RustCall, RustName};
pub use declarations::{
    handed, is_public, placed, Added, Ask, Asks, Captured, Causes, CellView, Class, Const, Default,
    Enum, Escapes, Function, KnownErrors, Lacking, Library, More, Moved, MovedAt, Needs, Param,
    Program, Raised, Says, Trait, Variant, Views,
};
pub use detaching::{containers, is_container, Detaching, Reason};
pub use kept::{Keeps, Kept, Lent};
pub use statements::{Cause, ErrorValue, Handler, Made, Stmt, StmtKind, Try};
pub use values::{
    Closure, Comprehension, DictComprehension, Each, Exit, Expr, ExprKind, Failing, Key, Piece,
    Rescue, Slot, Sort, Source, Spec, StaticCall, Test,
};
pub use variables::{Role, VarId, Variable};

pub use crate::contracts::Iteration;

/// A private calling convention for a specific call, covering both directions of the handoff.
#[derive(Clone, Debug)]
pub struct WorkerCall {
    pub site: Span,
    pub original: String,
    pub entry: String,
    pub views: Vec<usize>,
    pub payload: Option<crate::types::Type>,
}

/// One slot in a worker's result, or a local projection into it.
#[derive(Clone, Debug)]
pub struct Packed {
    pub ty: crate::types::Type,
    pub projected: bool,
    pub position: Option<usize>,
    /// A path checked before the arguments and borrowed for writing only after them.
    pub late: bool,
}

/// The implicit `__exit__` call that observes the way out of a scope.
pub const ON_EXIT: &str = "with.exit";

/// A constant at a use site, with the storage chosen by its declaration.
#[derive(Clone, Debug)]
pub struct ConstRef {
    pub name: String,
    pub lazy: bool,
}

/// Shifted spans from copied ancestor code or a monotonically renumbered merged `__init__`.
#[derive(Clone, Debug)]
pub enum CopiedSpan {
    /// A contiguous shifted copy of a foreign source file (`orig + offset`).
    Range { offset: usize, len: usize, source: Arc<SourceFile>, class_span: Span },
    /// Per-node spans assigned in execution order to a merged `__init__` body.
    Mapped {
        start: usize,
        end: usize,
        entries: BTreeMap<usize, (Arc<SourceFile>, Span)>,
        class_span: Span,
    },
}

impl CopiedSpan {
    /// Resolves a shifted span back to its original source file and span, if it belongs here.
    pub fn resolve(&self, span: Span) -> Option<(&SourceFile, Span)> {
        match self {
            CopiedSpan::Range { offset, len, source, .. } => {
                let start = span.start.checked_sub(*offset)?;
                let end = span.end.checked_sub(*offset)?;
                (end <= *len).then(|| (source.as_ref(), Span::new(start, end)))
            }

            CopiedSpan::Mapped { start, end, entries, .. } => {
                if span.start < *start || span.start > *end {
                    return None;
                }
                entries
                    .range(..=span.start)
                    .next_back()
                    .map(|(_, (source, orig))| (source.as_ref(), *orig))
            }
        }
    }

    /// Resolves a shifted span and returns a cloned `Arc<SourceFile>` for re-mapping.
    pub fn resolve_arc(&self, span: Span) -> Option<(Arc<SourceFile>, Span)> {
        match self {
            CopiedSpan::Range { offset, len, source, .. } => {
                let start = span.start.checked_sub(*offset)?;
                let end = span.end.checked_sub(*offset)?;
                (end <= *len).then(|| (source.clone(), Span::new(start, end)))
            }

            CopiedSpan::Mapped { start, end, entries, .. } => {
                if span.start < *start || span.start > *end {
                    return None;
                }
                entries
                    .range(..=span.start)
                    .next_back()
                    .map(|(_, (source, orig))| (source.clone(), *orig))
            }
        }
    }

    /// The span of the subclass name in the inheriting file.
    pub fn class_span(&self) -> Span {
        match self {
            CopiedSpan::Range { class_span, .. } | CopiedSpan::Mapped { class_span, .. } => {
                *class_span
            }
        }
    }

    /// Whether this entry holds any span originating from a file other than `own_name`.
    pub fn has_foreign(&self, own_name: &str) -> bool {
        match self {
            CopiedSpan::Range { source, .. } => source.name != own_name,
            CopiedSpan::Mapped { entries, .. } => {
                entries.values().any(|(source, _)| source.name != own_name)
            }
        }
    }
}
