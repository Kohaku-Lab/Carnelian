//! Writes steps in order, and numbers what they keep.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::program::{Function, Mode, Role, Variable};
use crate::source::Span;
use crate::steps::values::own_result;
use crate::steps::{
    ends, param_of, Body, Does, Kept, Kind, Line, Link, Make, Place, Slot, Step, Way,
};
use crate::types::Type;

/// A part of the language that has no steps yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    pub what: &'static str,
    pub span: Span,
    /// A local function and the name it would lose if passed on.
    pub passed: Option<(Slot, Slot)>,
}

/// What a function does. Its variables are the first slots, with the same numbers.
pub fn steps(function: &Function) -> Result<Body, Vec<Missing>> {
    for_views(function, false)
}

/// The same. With `cells`, a view of a dict that may have its values right in it goes through its keys.
pub fn for_views(function: &Function, cells: bool) -> Result<Body, Vec<Missing>> {
    let mut writer = Writer::new(&function.vars, function.span, cells);
    writer.shared.calls.clone_from(&function.worker_calls);
    writer.late.clone_from(&function.late);
    writer.rebound = super::closures::rebound(function);
    writer.gives_own = own_result(&function.gives_own).filter(|_| function.packed.is_empty());
    (writer.own_fields, writer.parents) = (function.own_fields.clone(), function.parents.clone());
    let lines = writer.block(|writer| writer.lines(&function.body));

    if !writer.missing.is_empty() {
        return Err(writer.missing);
    }
    let mut body = super::delivery::prepare(function, writer.slots, lines);
    super::done::let_go(&mut body);
    super::done::number(&mut body.lines, 0);
    Ok(body)
}

/// The steps of one function, while they are written.
pub struct Writer {
    pub slots: Vec<Kept>,
    pub cells: bool,
    pub(super) shared: super::statements::readers::Sharing,
    /// Extra arguments read when a local function is called.
    pub late: BTreeMap<Slot, Vec<Slot>>,
    pub direct: BTreeSet<Slot>,
    /// The parameters that variables are only other names for.
    pub same: BTreeMap<Slot, Slot>,
    /// The variables that are something else later on.
    pub rebound: BTreeSet<Slot>,
    /// What the caller gets itself, with no pointer to it.
    pub gives_own: Option<Type>,
    /// The fields that have their things themselves, by class and name, and the classes with others below them.
    own_fields: Arc<BTreeSet<(String, String)>>,
    pub parents: Arc<BTreeSet<String>>,
    /// The lines of the innermost block.
    pub(super) lines: Vec<Line>,
    ways: usize,

    /// How many blocks around this line do something on every way out.
    pub closing: usize,
    /// The loops around this line, from the outside in.
    pub loops: Vec<usize>,
    /// The errors caught around this line, with their stable aliases.
    pub caught: Vec<(Slot, Vec<Slot>)>,
    pub missing: Vec<Missing>,
    pub span: Span,
}

impl Writer {
    /// A writer that has these variables and no line.
    fn new(vars: &[Variable], span: Span, cells: bool) -> Self {
        let slots = vars.iter().map(|var| Kept {
            name: Some(var.name.clone()),
            ty: var.ty.clone(),
            kind: Kind::Value,
            site: var.site,
            given: match var.role {
                Role::Me(mode) | Role::Param(mode) => Some(mode),
                _ => None,
            },

            lambda: var.lambda,
            changes: var.changes,
            is_view: var.is_view,
            is_own: var.role == Role::Param(Mode::Take) && var.ty.can_be_own(),
            is_part: false,
            sequence_of: None,
            lent_by: None,
        });

        Self {
            slots: slots.collect(),
            cells,
            shared: super::statements::readers::Sharing::new(vars),
            late: BTreeMap::new(),
            direct: vars.iter().enumerate().filter_map(|(i, v)| v.direct.then_some(i)).collect(),
            same: BTreeMap::new(),
            rebound: BTreeSet::new(),
            gives_own: None,
            own_fields: Default::default(),
            parents: Default::default(),

            lines: Vec::new(),
            ways: 0,
            closing: 0,
            loops: Vec::new(),
            caught: Vec::new(),
            missing: Vec::new(),
            span,
        }
    }

    /// A slot for a value that has no name in the program.
    pub fn slot(&mut self, ty: Type) -> Slot {
        self.slot_of(ty, Kind::Value, false)
    }

    /// The same for one that gets other values later.
    pub fn changing(&mut self, ty: Type) -> Slot {
        self.slot_of(ty, Kind::Value, true)
    }

    /// What a slot has now, also when the variable gets another value later.
    pub fn still(&mut self, slot: Slot) -> Slot {
        // Nobody can let a `mutable` parameter be another thing, so its name says which one it is.
        let kept = &self.slots[slot];
        let is_given = |one: &Kept| one.given == Some(Mode::Mutable) && !one.ty.is_plain();
        let param = param_of(&self.slots, slot).filter(|of| *of == slot || kept.is_view);
        let is_lent = param.is_some_and(|of| is_given(&self.slots[of]));
        // A second pointer to what has its things itself would keep anybody from handing it over.
        let is_one = kept.ty.has_own_parts() && !self.rebound.contains(&slot);
        if kept.name.is_none() || !kept.changes || is_lent || is_one {
            return slot;
        }

        let now = self.slot(self.slots[slot].ty.clone());
        self.name(now, slot);
        now
    }

    /// A slot for something of this kind.
    pub fn slot_of(&mut self, ty: Type, kind: Kind, changes: bool) -> Slot {
        let ty = ty.held().clone();
        let (is_view, is_own, is_part, given) = (false, false, false, None);
        self.slots.push(Kept {
            name: None,
            ty,
            kind,
            site: 0,
            lambda: false,
            given,

            changes,
            is_view,
            is_own,
            is_part,
            sequence_of: None,
            lent_by: None,
        });
        self.slots.len() - 1
    }

    /// A slot for a thing itself, and no pointer to it.
    pub fn own_slot(&mut self, ty: Type) -> Slot {
        let slot = self.slot(ty);
        self.slots[slot].is_own = true;
        slot
    }

    /// The thing in a slot, for somebody who has it alone from now on.
    pub fn hands_over(&mut self, from: Slot) -> Slot {
        let into = self.own_slot(self.slots[from].ty.clone());
        self.push(Step::Call { into: Some(into), does: Does::HandsOver, args: vec![from] });
        into
    }

    /// The same thing for everybody here to share.
    pub fn holds(&mut self, own: Slot, into: Slot) {
        self.push(Step::Call { into: Some(into), does: Does::Holds, args: vec![own] });
    }

    /// A number for a loop or a scope.
    pub fn way(&mut self) -> usize {
        self.ways += 1;
        self.ways
    }

    /// Notes a part of the language that has no steps yet. The slot stands for its value.
    pub fn misses(&mut self, what: &'static str) -> Slot {
        self.missing.push(Missing { what, span: self.span, passed: None });
        self.slot(Type::None)
    }

    /// A function with live inputs needs those inputs at each call.
    pub fn passed_local(&mut self, var: Slot) -> Slot {
        let what = "passing a local function with rebound captures";
        let passed = Some((var, self.late[&var][0]));
        self.missing.push(Missing { what, span: self.span, passed });
        self.slot(Type::None)
    }

    /// Whether a place is right inside of a list or a dict that has its things itself.
    pub(super) fn is_part(&self, place: &Place) -> bool {
        let root = &self.slots[place.root];

        match place.path.last() {
            None | Some(Link::Known) => root.is_part,
            Some(Link::Item(_) | Link::Key(_)) => root.ty.has_own_parts(),
            Some(Link::Field(name)) => root
                .ty
                .key()
                .is_some_and(|class| self.own_fields.contains(&(class.to_owned(), name.clone()))),
            Some(_) => false,
        }
    }

    /// Whether a place is that of something lent. A value or a pointer that stands in it is as good as any other.
    pub(super) fn is_lent(&self, place: &Place) -> bool {
        let root = &self.slots[place.root];
        let is_inside = match place.path.as_slice() {
            [] | [Link::Known] => true,
            [Link::Item(_)] => !(root.is_part || root.ty.has_own_parts()) || self.is_part(place),
            _ => false,
        };
        is_inside && root.is_view && root.given.is_none() && root.sequence_of.is_none()
    }

    /// The next step. Behind one that goes away there is none.
    pub fn push(&mut self, mut step: Step) {
        // A variable gets its first value further in where each branch of an `if` has one for it.
        match &step {
            Step::Name { into, place } => self.note_part(*into, place),
            Step::Put { place, from } if place.path.is_empty() => {
                self.note_part(place.root, &Place::of(*from));
            }
            _ => {}
        }

        if let Step::Put { place, from } = &mut step {
            if !place.path.is_empty() && self.is_part(place) {
                *from = self.hands_over(*from);
            }
        }

        // Nobody gets to what stands behind a line that always leaves.
        let is_left = self.lines.last().is_some_and(|line| ends(std::slice::from_ref(line)));
        if !is_left {
            self.shared.redirect(&mut step, self.span);
            self.lines.push(Line { number: 0, step, span: self.span });
        }
    }

    /// The lines that `write` writes, as a block of their own.
    pub fn block(&mut self, write: impl FnOnce(&mut Self)) -> Vec<Line> {
        let around = std::mem::take(&mut self.lines);
        write(self);
        std::mem::replace(&mut self.lines, around)
    }

    /// Something new in a slot of its own.
    pub fn make(&mut self, what: Make, ty: Type) -> Slot {
        let into = self.slot(ty);
        self.push(Step::Make { into, what });
        into
    }

    /// What a call gives, in a slot of its own.
    pub fn call(&mut self, does: Does, args: Vec<Slot>, ty: Type) -> Slot {
        let into = self.slot(ty);
        if let Does::Crate(call) = &does {
            self.slots[into].is_view = call.lends_items();
        }
        self.push(Step::Call { into: Some(into), does, args });
        into
    }

    /// Lets `into` be what is in `from`.
    pub fn name(&mut self, into: Slot, from: Slot) {
        self.push(Step::Name { into, place: Place::of(from) });
    }

    /// Gives a slot that has a value another one.
    pub fn put(&mut self, into: Slot, from: Slot) {
        self.push(Step::Put { place: Place::of(into), from });
    }

    /// Goes on somewhere else.
    pub fn leave(&mut self, to: Way, with: Option<Slot>) {
        self.push(Step::Leave { to, with });
    }
}
