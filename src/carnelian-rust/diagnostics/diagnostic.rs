//! What a stage says about a program that is wrong.

use std::sync::Arc;

use crate::source::{SourceFile, Span};

/// The sort of mistake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Syntax,
    Name,
    Type,
    Error,
    /// What rustc says about Rust in a program.
    Rust,
    Warning,
    /// What a program copies, which is no mistake.
    Copy,
    /// A text index that walks characters from the start, which is no mistake.
    Scan,
}

impl Kind {
    /// The word the user sees for it.
    pub fn word(self) -> &'static str {
        match self {
            Kind::Syntax => "syntax",
            Kind::Name => "name",
            Kind::Type => "type",
            Kind::Error => "error",
            Kind::Rust => "rust",
            Kind::Warning => "warning",
            Kind::Copy => "copy",
            Kind::Scan => "scan",
        }
    }
}

/// One way out: what it means, and what to write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repair {
    pub means: String,
    pub write: String,
    /// A complete change to the source, when the repair needs no more decisions.
    pub edit: Option<(Span, String)>,
}

/// One mistake in a program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub kind: Kind,
    /// The defining source when a diagnostic belongs to an embedded module.
    pub origin: Option<Arc<SourceFile>>,
    pub span: Span,
    pub message: String,
    /// The first one is the one to take in most cases.
    pub repairs: Vec<Repair>,
}

impl Diagnostic {
    /// A mistake without a repair.
    pub fn new(kind: Kind, span: Span, message: impl Into<String>) -> Self {
        Self { kind, origin: None, span, message: message.into(), repairs: Vec::new() }
    }

    /// The same mistake with one more repair to choose.
    pub fn or(mut self, means: impl Into<String>, write: impl Into<String>) -> Self {
        self.repairs.push(Repair { means: means.into(), write: write.into(), edit: None });
        self
    }

    /// Attach a concrete edit to the last suggestion.
    pub fn edit(mut self, span: Span, replacement: impl Into<String>) -> Self {
        if let Some(last) = self.repairs.last_mut() {
            last.edit = Some((span, replacement.into()));
        }
        self
    }
}
