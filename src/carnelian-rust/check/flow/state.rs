//! What the check knows at one line, and what it knows where two ways meet.

use std::collections::{BTreeSet, HashSet};

use crate::check::sharing::Heap;
use crate::diagnostics::Diagnostic;
use crate::program::{Expr, VarId};
use crate::source::Span;

/// A variable or field chain (`x`, `self.head`, `a.b.c`) known not to be `None`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct KnownPlace {
    pub var: VarId,
    pub fields: Vec<String>,
}

/// What is known at a line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// The objects, and which variables have them.
    pub heap: Heap,
    /// The variables that have no value yet.
    pub unset: HashSet<VarId>,
    /// The variables and field chains that are not `None`.
    pub known: BTreeSet<KnownPlace>,
}

/// A loop, while its body is read.
pub struct Loop {
    /// Where it stands, with its body.
    pub span: Span,
    /// The variables for what it goes through.
    pub items: Vec<VarId>,
    /// What it goes through.
    pub places: Vec<Gone>,
    /// Where the first of that is among what all loops go through.
    pub base: usize,
    /// Its items, each with where that is what it comes from.
    pub from: Vec<(VarId, usize)>,
    /// What is known at each `break` and `continue`.
    pub exits: Vec<State>,
    /// Whether the line at hand is only read when the loop is over behind it.
    pub is_ending: bool,
    /// What is wrong with a change on such a line, should an item of the loop change, too.
    pub put_off: Vec<Diagnostic>,
}

/// Something that a loop goes through.
#[derive(Clone, Debug)]
pub struct Gone {
    pub place: Expr,
    /// Whether only the keys of a dict are looked at.
    pub is_keys: bool,
}

impl State {
    /// What is known where this way and `other` meet: what may be so on one of them may be so, and
    /// what is sure is so on both.
    pub fn meet(&mut self, other: &State) {
        self.heap.meet(&other.heap);
        self.unset.extend(&other.unset);
        self.known.retain(|name| other.known.contains(name));
    }

    /// Forgets the variables from `count` on.
    pub fn cut(&mut self, count: usize) {
        self.heap.vars.truncate(count);
        self.unset.retain(|var| *var < count);
        self.known.retain(|place| place.var < count);
    }
}
