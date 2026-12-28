//! What the check knows while it goes through a module.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::check::crates::Taken;
use crate::check::flow::{Binding, Loop, Mention, State};
use crate::check::nearest::nearest;
use crate::check::values::Frame;
use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::Apis;
use crate::program::{Expr, ExprKind, Mode, Param, Role, Variable};
use crate::source::Span;
use crate::types::Type;

/// What a function takes and gives, or what a class holds.
#[derive(Clone)]
pub struct Head {
    pub params: Vec<Param>,
    /// What a method may do with its `self`.
    pub receiver: Option<Mode>,
    /// The parameters as they were written.
    pub written: Vec<String>,
    /// For a class, the class itself.
    pub gives: Type,
    /// The names of the errors it may raise.
    pub raises: Vec<String>,
    pub is_class: bool,
    /// Whether it is a class that can be raised.
    pub is_error: bool,
}

/// The names that are known, and what is wrong so far.
#[derive(Default)]
pub struct Checker {
    /// The functions and classes of the module.
    pub heads: HashMap<String, Head>,
    /// The methods, by class and name.
    pub methods: HashMap<(String, String), Head>,
    /// The names of the classes, which are known before their heads are.
    pub classes: HashSet<String>,
    /// Those of them that Python may use.
    pub pythons: HashSet<String>,
    /// Those of them that are errors.
    pub errors: HashSet<String>,
    pub found: Vec<Diagnostic>,
    /// The crates that the module takes names from.
    pub apis: Apis,
    /// What each name from a crate means.
    pub taken: BTreeMap<String, Taken>,
    /// Whether the next value is gone through.
    pub is_source: bool,
    /// The functions and methods whose result may hold what they were given, by the class and the
    /// name of each.
    pub keeping: HashSet<(Option<String>, String)>,
    /// Those of them where the result itself may be what was given.
    pub returning: HashSet<(Option<String>, String)>,
    /// Those that may put something they were given into what they change.
    pub storing: HashSet<(Option<String>, String)>,
    /// Each function that changes what it was lent, with a type of object that it changes there.
    pub changing: HashSet<((Option<String>, String), Type)>,
    /// The class and the name of the function that is being checked.
    pub at: (Option<String>, String),

    /// The variables of the function that is being checked.
    pub vars: Vec<Variable>,
    /// What each name means at this line.
    pub names: HashMap<String, Binding>,
    /// Names that had a value only in a block that is over.
    pub gone: HashSet<String>,
    /// What the names meant in each block around this one, from the outside in.
    pub around: Vec<HashMap<String, Binding>>,
    /// What else is known at this line.
    pub state: State,
    /// Where this line begins.
    pub line: usize,
    /// Every name that the function looks at.
    pub mentions: Vec<Mention>,
    /// How many blocks are around this line.
    pub depth: usize,
    /// The loops around this line, from the outside in.
    pub loops: Vec<Loop>,

    /// The names that mean what another name means, or a part of it.
    pub aliases: Vec<Binding>,
    /// Where names stand that need a variable of their own.
    pub apart: HashSet<usize>,
    /// Whether the function has to be checked again, because of what was found out on the way.
    pub again: bool,

    /// What the function has to give.
    pub gives: Type,
    /// The errors it may raise.
    pub raises: Vec<String>,
    /// What `or raise` and `or stop` around the value at hand say, from the outside in.
    pub rescues: Vec<Frame>,
    /// Whether the next object that is made stands behind a `raise`.
    pub is_raising: bool,
}

impl Checker {
    /// Notes a mistake without a repair.
    pub fn wrong(&mut self, kind: Kind, span: Span, message: impl Into<String>) {
        self.found.push(Diagnostic::new(kind, span, message));
    }

    /// Notes a type mistake with a repair.
    pub fn wrong_type(&mut self, span: Span, message: String, means: &str, write: String) {
        self.found.push(Diagnostic::new(Kind::Type, span, message).or(means, write));
    }

    /// Notes that a name is not there, and offers the nearest of `known`.
    pub fn unknown<'a>(
        &mut self,
        span: Span,
        message: String,
        name: &str,
        known: impl Iterator<Item = &'a str>,
    ) {
        let wrong = Diagnostic::new(Kind::Name, span, message);

        self.found.push(match nearest(name, known) {
            Some(near) => wrong.or("the nearest name", near),
            None => wrong,
        });
    }

    /// A value that is worked out once and then used by `body`. A variable is there already.
    pub fn once(
        &mut self,
        name: &str,
        value: Expr,
        body: impl FnOnce(&mut Self, Expr) -> Expr,
    ) -> (ExprKind, Type) {
        let is_there = matches!(value.kind, ExprKind::Local(_) | ExprKind::Int(_));
        if is_there {
            let body = body(self, value);
            return (body.kind, body.ty);
        }

        let (ty, span) = (value.ty.clone(), value.span);
        let var = self.variable(name, ty, Role::Waiting, span);
        self.land(var, &value);

        let local = self.local(var, span);
        let body = body(self, local);
        let ty = body.ty.clone();
        (ExprKind::Hold { var, value: Box::new(value), body: Box::new(body) }, ty)
    }
}
