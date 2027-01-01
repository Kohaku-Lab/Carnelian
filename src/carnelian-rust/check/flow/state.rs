//! What the check knows at one line, and what it knows where two ways meet.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::program::{Expr, VarId};
use crate::source::Span;
use crate::types::Type;

/// A variable or field chain (`x`, `self.head`, `a.b.c`) known not to be `None`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct KnownPlace {
    pub var: VarId,
    pub fields: Vec<String>,
}

impl KnownPlace {
    /// Whether it is this place, or a field below it.
    pub fn is_in(&self, place: &KnownPlace) -> bool {
        self.var == place.var && self.fields.starts_with(&place.fields)
    }
}

/// The alternatives ruled out by tests along a path.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub present: bool,
    pub excluded: BTreeSet<Type>,
    /// A closed set of types still possible after a test of several types.
    pub possible: Vec<Type>,
    /// The class of the object, where the program asked for one below that of the place.
    pub kind: Option<Type>,
}

impl Facts {
    /// The alternatives from both paths, unless either path admits an unknown type.
    fn join_types(&mut self, other: &Self) {
        if self.possible.is_empty() || other.possible.is_empty() {
            self.possible.clear();
            return;
        }

        for ty in &other.possible {
            if !self.possible.contains(ty) {
                self.possible.push(ty.clone());
            }
        }
    }
}

/// What is known at a line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// The variables that have no value yet.
    pub unset: HashSet<VarId>,
    /// Captures and async declarations handed to tasks on at least one incoming path.
    pub sent: BTreeMap<VarId, Span>,
    /// The types ruled out for variables and field chains.
    pub known: BTreeMap<KnownPlace, Facts>,
}

/// A loop, while its body is read.
pub struct Loop {
    /// Where it stands, with its body.
    pub span: Span,
    /// The variables for what it goes through.
    pub items: Vec<VarId>,
    /// What it goes through.
    pub places: Vec<Gone>,
    /// What is known at each `break` and `continue`.
    pub exits: Vec<State>,
}

/// Something that a loop goes through.
#[derive(Clone, Debug)]
pub struct Gone {
    pub place: Expr,
}

impl State {
    /// What is known where this way and `other` meet: what may be so on one of them may be so, and
    /// what is sure is so on both.
    pub fn meet(&mut self, other: &State) {
        self.unset.extend(&other.unset);
        self.sent.extend(&other.sent);

        self.known.retain(|place, facts| {
            let Some(also) = other.known.get(place) else { return false };
            facts.present &= also.present;
            facts.excluded.retain(|ty| also.excluded.contains(ty));
            facts.join_types(also);
            if facts.kind != also.kind {
                facts.kind = None;
            }
            facts.present || facts.kind.is_some() || !facts.excluded.is_empty()
        });
    }

    /// Forgets the variables from `count` on.
    pub fn cut(&mut self, count: usize) {
        self.unset.retain(|var| *var < count);
        self.sent.retain(|var, _| *var < count);
        self.known.retain(|place, _| place.var < count);
    }
}
