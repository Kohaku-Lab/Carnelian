//! What stands behind `case`.

use crate::source::Span;
use crate::syntax::tree::{Expr, Name, Stmt, StmtKind};

/// One `case` of a `match`, with the lines that belong to it.
#[derive(Clone, Debug)]
pub struct Arm {
    pub case: Case,
    /// What has to hold besides, behind `if`.
    pub guard: Option<Expr>,
    pub body: Vec<Stmt>,
    /// Whether a value stands there, of which the body is the line that takes it.
    pub gives: bool,
}

impl Arm {
    /// The value that stands there, if it is one.
    pub fn given(&self) -> Option<&Expr> {
        let [line] = self.body.as_slice() else { return None };
        match &line.kind {
            _ if !self.gives => None,
            StmtKind::Return(given) => given.as_ref(),
            StmtKind::Assign { value, .. } | StmtKind::Put { value, .. } => Some(value),
            _ => None,
        }
    }
}

/// What a value is compared with, and where that stands.
#[derive(Clone, Debug)]
pub struct Case {
    pub kind: CaseKind,
    pub span: Span,
}

/// How a value has to be made.
#[derive(Clone, Debug)]
pub enum CaseKind {
    /// `_`
    Any,
    /// A name for the value, whatever it is.
    Name(Name),
    /// A number, a text, `True`, `False` or `None`.
    Value(Expr),
    /// `[a, b]`
    List(Vec<Case>),
    /// `(a, b)`
    Tuple(Vec<Case>),
    /// `*name` in a list, for all that the others leave. Without a name it is `*_`.
    Rest(Option<Name>),
    /// `Shape.Circle(r)`, `Point(x=0)`
    Made {
        path: Vec<Name>,
        /// What is in the brackets, if there are some.
        parts: Option<Vec<CasePart>>,
    },
    /// `a | b`
    Either(Vec<Case>),
    /// `case as name`
    As(Box<Case>, Name),
}

/// A case for a part of an object, which may say which part.
#[derive(Clone, Debug)]
pub struct CasePart {
    pub name: Option<Name>,
    pub case: Case,
}

impl Case {
    /// The cases right inside this one.
    pub fn children(&self) -> Vec<&Case> {
        match &self.kind {
            CaseKind::List(all) | CaseKind::Tuple(all) | CaseKind::Either(all) => {
                all.iter().collect()
            }
            CaseKind::Made { parts, .. } => parts.iter().flatten().map(|part| &part.case).collect(),
            CaseKind::As(inner, _) => vec![inner],
            _ => vec![],
        }
    }
}
