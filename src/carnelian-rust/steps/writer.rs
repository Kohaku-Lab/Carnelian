//! Writes steps in order, and numbers what they keep.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::program::{Function, Mode, Role, Variable};
use crate::source::Span;
use crate::steps::{Body, Does, Kept, Kind, Line, Link, Make, Place, Slot, Step, Way};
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
    let mut writer = Writer::new(&function.vars, function.span);
    writer.late = super::captures::late(function);
    writer.gives_own = own_result(&function.gives_own);
    writer.own_fields = function.own_fields.clone();
    let lines = writer.block(|writer| writer.lines(&function.body));

    match writer.missing.is_empty() {
        true => {
            let mut body = Body { slots: writer.slots, lines };
            super::done::let_go(&mut body);
            super::done::number(&mut body.lines, 0);
            Ok(body)
        }
        false => Err(writer.missing),
    }
}

/// What a function hands over, if `own` says anything about its result.
pub fn own_result(gives_own: &Option<Box<Type>>) -> Option<Type> {
    let ty = gives_own.as_deref()?;
    (ty.can_be_own() || matches!(ty, Type::Tuple(_))).then(|| ty.clone())
}

/// The steps of one function, while they are written.
pub struct Writer {
    pub slots: Vec<Kept>,
    /// Extra arguments read when a local function is called.
    pub late: BTreeMap<Slot, Vec<Slot>>,
    /// What the caller gets itself, with no pointer to it.
    pub gives_own: Option<Type>,
    /// The fields that have their things themselves, by the class and the name.
    own_fields: Arc<BTreeSet<(String, String)>>,
    /// The lines of the innermost block.
    pub(super) lines: Vec<Line>,
    ways: usize,

    /// How many blocks around this line do something on every way out.
    pub closing: usize,
    /// The loops around this line, from the outside in.
    pub loops: Vec<usize>,
    /// The errors that the `except` around this line have.
    pub caught: Vec<Slot>,
    pub missing: Vec<Missing>,
    pub span: Span,
}

impl Writer {
    /// A writer that has these variables and no line.
    fn new(vars: &[Variable], span: Span) -> Self {
        let slots = vars.iter().map(|var| Kept {
            name: Some(var.name.clone()),
            ty: var.ty.clone(),

            kind: Kind::Value,
            site: var.site,
            given: match var.role {
                Role::Me(mode) | Role::Param(mode) => Some(mode),
                _ => None,
            },

            changes: var.changes,
            is_view: var.is_view,
            is_own: var.role == Role::Param(Mode::Take) && var.ty.can_be_own(),
            is_part: false,
            is_lent: false,
            lent_by: None,
        });

        Self {
            slots: slots.collect(),
            late: BTreeMap::new(),
            gives_own: None,
            own_fields: Default::default(),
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
        if self.slots[slot].name.is_none() || !self.slots[slot].changes {
            return slot;
        }

        let now = self.slot(self.slots[slot].ty.clone());
        self.name(now, slot);
        now
    }

    /// A slot for something of this kind.
    pub fn slot_of(&mut self, ty: Type, kind: Kind, changes: bool) -> Slot {
        let ty = ty.held().clone();
        let (is_view, is_own, is_part, is_lent) = (false, false, false, false);
        let given = None;
        self.slots.push(Kept {
            name: None,
            ty,
            kind,
            site: 0,
            given,

            changes,
            is_view,
            is_own,
            is_part,
            is_lent,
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
        let does = if self.slots[into].is_lent { Does::HoldsLent } else { Does::Holds };
        self.push(Step::Call { into: Some(into), does, args: vec![own] });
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

    /// Whether a call would have the things of a list in two places, where each stands in one alone.
    fn doubles(&self, does: &Does, args: &[Slot]) -> bool {
        // A function of the program gets a pointer so far, and a method has one as its `self`.
        let calls = matches!(
            does.itself(),
            Does::Function { .. } | Does::Method { .. } | Does::Static { .. } | Does::Value
        );
        let is_place =
            |slot: &Kept| slot.is_part || slot.is_lent && matches!(slot.ty, Type::Class(..));
        if calls && args.iter().any(|arg| is_place(&self.slots[*arg])) {
            return true;
        }

        let has_own = args.iter().any(|arg| self.slots[*arg].ty.has_own_parts());
        has_own && does.doubles_parts()
    }

    /// Whether a place is right inside of a list or a dict that has its things itself.
    fn is_part(&self, place: &Place) -> bool {
        let root = &self.slots[place.root];

        match place.path.last() {
            None => root.is_part,
            Some(Link::Item(_) | Link::Key(_)) => root.ty.has_own_parts(),
            Some(Link::Field(name)) => root
                .ty
                .key()
                .is_some_and(|class| self.own_fields.contains(&(class.to_owned(), name.clone()))),
            Some(_) => false,
        }
    }

    /// The next step. Behind one that goes away there is none.
    pub fn push(&mut self, step: Step) {
        let step = match step {
            Step::Put { place, from } if !place.path.is_empty() && self.is_part(&place) => {
                let from = self.hands_over(from);
                Step::Put { place, from }
            }

            Step::Name { into, place } => {
                self.slots[into].is_part |= self.is_part(&place);
                self.slots[into].is_lent |= place.path.is_empty() && self.slots[place.root].is_lent;
                if self.slots[place.root].is_view
                    && self.slots[place.root].given.is_none()
                    && matches!(place.path.as_slice(), [] | [Link::Known] | [Link::Item(_)])
                {
                    self.slots[into].is_view = true;
                }
                Step::Name { into, place }
            }

            Step::Call { does, args, into } if self.doubles(&does, &args) => {
                self.misses("this with things that stand right in a list");
                Step::Call { does, args, into }
            }
            step => step,
        };

        let is_left = self.lines.last().is_some_and(|line| matches!(line.step, Step::Leave { .. }));
        if !is_left {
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

    /// Goes on somewhere else unless `on` holds.
    pub fn unless(&mut self, on: Slot, to: Way) {
        let no = self.block(|writer| writer.leave(to, None));
        self.push(Step::Choose { on, yes: Vec::new(), no });
    }
}
