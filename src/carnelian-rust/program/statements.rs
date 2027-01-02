//! The lines of a function.

use crate::program::{Arm, Each, Exit, Expr, ExprKind, Slot, VarId};
use crate::source::Span;
use crate::syntax::tree::RustLine;

/// A line, and where it stands.
#[derive(Clone, Debug)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

/// An error expression and the name used for its static type in the current module.
#[derive(Clone, Debug)]
pub struct ErrorValue {
    pub value: Expr,
    pub name: String,
}

/// The cause of a raised value, independent of the error's destination.
#[derive(Clone, Debug)]
pub enum Cause {
    Keep,
    Caught,
    Clear,
    Given(Box<ErrorValue>),
}

/// What a line does.
#[derive(Clone, Debug)]
pub enum StmtKind {
    Pass,
    /// Nothing comes here: the call before it never comes back.
    Exited,
    Break,
    Continue,
    Return(Option<Expr>),
    Yield(Expr),
    /// The error goes away from here. In an `except` it may have the one that came as its cause.
    Raise {
        error: ErrorValue,
        cause: Cause,
        exit: Exit,
    },
    /// The error that came to an `except` goes on.
    Again {
        errors: Vec<String>,
        exit: Exit,
    },
    /// A variable that gets its first value in every branch of the next line.
    Declare(VarId),
    /// A variable gets a value.
    Set {
        var: VarId,
        value: Expr,
        is_first: bool,
    },
    /// New variables get the parts of a tuple.
    Unpack {
        slot: Slot,
        value: Expr,
    },
    /// A part of something gets a value.
    Put {
        place: Expr,
        value: Expr,
    },
    /// `place op= value`. The variable `old` is what is there before.
    Update {
        place: Expr,
        old: VarId,
        made: Made,
    },
    /// Two items of a list change places.
    Swap {
        of: Expr,
        first: Expr,
        second: Expr,
    },
    /// An entry of a dict goes.
    Delete(Expr),
    If {
        condition: Expr,
        body: Vec<Stmt>,
        otherwise: Vec<Stmt>,
    },
    While {
        condition: Expr,
        body: Vec<Stmt>,
    },
    For {
        each: Box<Each>,
        body: Vec<Stmt>,
    },
    /// The first arm whose case is for the subject.
    Match {
        subject: Expr,
        arms: Vec<Arm>,
    },
    Try(Box<Try>),
    /// Independent computations that finish before the next line.
    Together(Vec<Stmt>),
    /// The program ends here when the condition does not hold.
    Assert {
        condition: Expr,
        message: Option<Expr>,
        show_values: bool,
    },
    /// A value nobody takes, such as a call.
    Value(Expr),
    /// All that a function does, written in Rust.
    Rust(Vec<RustLine>),
}

/// Lines that may fail, and what happens then.
#[derive(Clone, Debug)]
pub struct Try {
    /// Which `try` of the function it is.
    pub number: usize,
    pub body: Vec<Stmt>,
    pub handlers: Vec<Handler>,
    /// What happens on every way out.
    pub finally: Vec<Stmt>,
}

/// What `place op= value` does with what is there.
#[derive(Clone, Debug)]
pub enum Made {
    /// This value takes its place.
    Another(Expr),
    /// This call changes it where it is.
    InPlace(Expr),
    /// The items of a list come so many times.
    Repeated(Expr),
}

impl Made {
    /// The value that is worked out.
    pub fn value(&self) -> &Expr {
        match self {
            Made::Another(value) | Made::InPlace(value) | Made::Repeated(value) => value,
        }
    }
}

/// The lines for some errors.
#[derive(Clone, Debug)]
pub struct Handler {
    /// The errors that come here.
    pub errors: Vec<String>,
    /// Instantiated Rust error types, by the names caught here.
    pub concrete: Vec<(String, crate::types::Type)>,
    /// Whether the program names one error, so that no other can come.
    pub is_one: bool,
    /// The variable for the error, and whether that has only what the error says.
    pub var: Option<(VarId, bool)>,
    pub body: Vec<Stmt>,
}

impl Stmt {
    /// The values right in this line, without those in its blocks.
    pub fn values(&self) -> Vec<&Expr> {
        match &self.kind {
            StmtKind::Yield(value)
            | StmtKind::Return(Some(value))
            | StmtKind::Unpack { value, .. } => vec![value],
            StmtKind::Raise { error, cause: Cause::Given(one), .. } => {
                vec![&error.value, &one.value]
            }
            StmtKind::Raise { error, .. } => vec![&error.value],
            StmtKind::Assert { condition, message, .. } => {
                std::iter::once(condition).chain(message).collect()
            }

            StmtKind::Set { value, .. } | StmtKind::Value(value) => vec![value],
            StmtKind::Put { place, value } => vec![place, value],
            StmtKind::Update { place, made, .. } => vec![place, made.value()],

            StmtKind::Swap { of, first, second } => vec![of, first, second],
            StmtKind::Delete(place) => vec![place],
            StmtKind::If { condition, .. } | StmtKind::While { condition, .. } => vec![condition],
            StmtKind::For { each, .. } => each.values(),
            StmtKind::Match { subject, arms } => {
                let guards = arms.iter().filter_map(|arm| arm.guard.as_ref());
                std::iter::once(subject).chain(guards).collect()
            }
            _ => vec![],
        }
    }

    /// The blocks below this line.
    pub fn blocks(&self) -> Vec<&[Stmt]> {
        match &self.kind {
            StmtKind::If { body, otherwise, .. } => vec![body, otherwise],
            StmtKind::While { body, .. }
            | StmtKind::For { body, .. }
            | StmtKind::Together(body) => vec![body],

            StmtKind::Match { arms, .. } => arms.iter().map(|arm| arm.body.as_slice()).collect(),
            StmtKind::Try(one) => {
                let caught = one.handlers.iter().map(|handler| handler.body.as_slice());
                std::iter::once(one.body.as_slice())
                    .chain(caught)
                    .chain([one.finally.as_slice()])
                    .collect()
            }

            _ => vec![],
        }
    }

    /// Whether this stands behind a call that never comes back.
    pub fn exits(&self) -> bool {
        matches!(self.kind, StmtKind::Exited)
    }

    /// Whether the line after this one is never reached.
    pub fn ends_block(&self) -> bool {
        let ends = |lines: &[Stmt]| lines.iter().any(Stmt::ends_block);

        match &self.kind {
            StmtKind::Break | StmtKind::Continue | StmtKind::Exited => true,
            StmtKind::Return(_) | StmtKind::Rust(_) => true,
            StmtKind::Raise { .. } | StmtKind::Again { .. } => true,
            StmtKind::Assert { condition, .. } => matches!(condition.kind, ExprKind::Bool(false)),
            StmtKind::If { body, otherwise, .. } => ends(body) && ends(otherwise),
            StmtKind::Match { arms, .. } => arms.iter().all(|arm| ends(&arm.body)),
            StmtKind::Try(one) => {
                let is_through = ends(&one.body);
                ends(&one.finally) || is_through && one.handlers.iter().all(|one| ends(&one.body))
            }

            StmtKind::While { condition, body } => {
                matches!(condition.kind, ExprKind::Bool(true)) && !body.iter().any(Stmt::breaks)
            }
            _ => false,
        }
    }

    /// Whether this line leaves the loop around it.
    fn breaks(&self) -> bool {
        match &self.kind {
            StmtKind::Break => true,
            StmtKind::If { .. } | StmtKind::Match { .. } | StmtKind::Try(_) => {
                self.blocks().into_iter().flatten().any(Stmt::breaks)
            }
            _ => false,
        }
    }
}
