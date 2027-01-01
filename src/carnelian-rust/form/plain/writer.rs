//! A function while its steps become Rust.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::diagnostics::Diagnostic;
use crate::form::declarations::Errors;
use crate::form::loops::Sources;
use crate::form::plain::flow::{Frame, Raises};
use crate::form::plain::variables::is_value;
use crate::form::plain::variables::{anywhere, changing, unread, Begins, How, Names};
use crate::form::plain::Places;
use crate::form::rust::{self, Copy, Expr, Helper, Scan, Stmt, StmtKind};
use crate::form::updates::Updates;
use crate::homes::{From, Home, Homes, Reach};
use crate::layout;
use crate::program::{Function, Program};
use crate::source::Span;
use crate::steps::{ends, Body, Slot};

/// What the lines of a function copy, how often they ask for that, and where they look for a character.
#[derive(Default)]
pub struct Told {
    pub copies: Vec<Copy>,
    pub clones: usize,
    pub scans: Vec<Scan>,
}

/// The lines of one function, with all that is known about its slots.
pub struct Plain<'a> {
    pub program: &'a Program,
    pub slices: Option<&'a crate::program::Buffers>,
    pub body: &'a Body,
    pub(super) jobs: super::together::Jobs,
    pub homes: &'a Homes,
    pub reach: &'a Reach,
    pub errors: &'a Errors,
    pub places: Places<'a>,
    pub helpers: &'a mut BTreeSet<Helper>,
    pub names: Names,
    /// For each slot, whether it is a parameter for a thing that may stand anywhere.
    pub anywhere: Vec<bool>,
    /// Those of them that are known to be of the very class of their type at the step at hand.
    pub settled: BTreeSet<Slot>,
    /// Items lent by a view whose caller chooses how to store them, and whether they change.
    pub cells: BTreeMap<Slot, bool>,
    pub fresh: BTreeSet<Slot>,
    /// The errors of other files that this one makes its own `ParseError` of.
    pub parses: BTreeSet<String>,
    pub shown_types: BTreeSet<String>,

    /// Names that no program says, for values that wait until something else is done.
    pub temporary: HashSet<String>,
    /// Receivers of crate methods that take `&self` by the dot call itself.
    pub auto_borrow: HashSet<String>,
    pub(super) begins: Begins,
    /// By the number of the slot.
    pub(super) changing: Vec<bool>,
    pub(super) unread: Vec<bool>,
    replaced: bool,
    /// The loops, scopes and `try` around the line at hand, from the outside in.
    pub(super) frames: Vec<Frame<'a>>,
    /// The labels that something goes to.
    pub(super) labels: BTreeSet<String>,
    /// What the function or the closure at hand gives where it fails.
    pub(super) raises: Raises,
    /// The name through which a function with a `yield` gives its items.
    pub(super) output: Option<String>,
    /// For each slot with an error of a function that raises several, that function.
    pub(super) raised_by: HashMap<Slot, String>,
    /// The errors that come to each `try`, by its number.
    pub(super) caught: HashMap<usize, Vec<String>>,
    /// For each slot with one of several errors, the one that it is in the lines at hand.
    pub(super) exact: HashMap<Slot, String>,

    /// The loops that ask for what they go through.
    pub sources: Sources,
    pub(crate) updates: Updates,
    /// Whether a list may be sorted where it is.
    pub(crate) sorts: bool,
    /// Whether a test and a read of a variant can share its pattern.
    pub(crate) cases: bool,
    /// Whether `?` and `map_err` may stand for a `match`.
    pub(crate) questions: bool,
    /// The things that are open at the line at hand, with the names of what is in them.
    pub(super) open: Vec<(Slot, String)>,
    /// How the value at hand came to be.
    pub(super) comes: From,
    /// The part of the program that the line at hand comes from.
    pub span: Span,
    /// Its number, and how many loops are around it.
    pub(super) number: usize,
    pub(super) turns: usize,
    pub told: Told,
    /// The first part of the function that nothing here can write yet.
    pub missing: Option<Diagnostic>,
}

impl<'a> Plain<'a> {
    /// A function of a program, or a method of `class`, with what was decided about it.
    pub fn new(
        program: &'a Program,
        (function, class): (&Function, Option<&str>),
        (body, homes, reach): (&'a Body, &'a Homes, &'a Reach),
        (errors, places): (&'a Errors, Places<'a>),
        helpers: &'a mut BTreeSet<Helper>,
    ) -> Self {
        let begins = Begins::new(body);
        let (unread, replaced) = unread(body, homes);
        let (anywhere, cells, fresh) = anywhere(program, (function, class), body);

        Self {
            program,
            slices: None,
            jobs: super::together::Jobs::new(program, &function.name, class),
            body,
            homes,
            reach,
            errors,
            places,
            helpers,
            names: Names::new(program, (function, &anywhere), body, &unread),

            changing: changing(body, homes, &begins, &cells),
            anywhere,
            settled: BTreeSet::new(),
            cells,
            fresh,
            parses: BTreeSet::new(),
            shown_types: BTreeSet::new(),
            temporary: HashSet::new(),
            auto_borrow: HashSet::new(),
            unread,
            replaced,
            begins,

            frames: Vec::new(),
            labels: BTreeSet::new(),
            output: function.yields.then(String::new),
            raises: Raises::of(function, class),
            raised_by: HashMap::new(),
            caught: HashMap::new(),
            exact: HashMap::new(),
            open: Vec::new(),
            comes: From::New,

            sources: Sources::default(),
            updates: Updates::default(),
            sorts: false,
            cases: false,
            questions: false,
            span: function.span,
            number: 0,
            turns: 0,
            told: Told::default(),
            missing: None,
        }
    }

    /// Opens a thing for some lines, so that names can lead into it.
    pub fn opens(&mut self, slot: Slot, mutable: bool) -> StmtKind {
        let method = if mutable { "borrow_mut" } else { self.reading(slot) };
        let value = self.name(slot).method(method, vec![]);
        let name = self.names.opened(slot);
        self.open.push((slot, name.clone()));
        StmtKind::Let { mutable, name, ty: None, value: Some(value) }
    }

    /// Writes the lines of the function, and what its head says about the parameters.
    pub fn write(&mut self, made: &mut rust::Function) {
        self.jobs.cooperative = made.is_async && made.name.starts_with("__crn_wait_");
        if self.output.is_some() {
            let pauses = super::flow::suspends(&self.body.lines);
            let out = self.names.fresh(if pauses { "out" } else { "_out" });
            self.output = Some(out.clone());
            let site = self.places.site(self.span);
            made.producer = Some(rust::Producer { output: out, site, inputs: Vec::new() });
        }

        self.questions &= !self.jobs.cooperative;
        made.is_replaced = self.replaced;
        let given = self.body.slots.iter().enumerate().filter(|(_, kept)| kept.given.is_some());
        let given: Vec<Slot> = given.map(|(slot, _)| slot).collect();
        let is_me = usize::from(made.receiver.is_some());
        for (param, slot) in made.params.iter_mut().zip(given.iter().skip(is_me)) {
            param.name = self.names.of(*slot).to_owned();
            param.mutable = self.changing[*slot];
            if let Some(producer) = &mut made.producer {
                self.retain_input(producer, param, *slot);
            }
        }

        let me = given.first().filter(|_| made.receiver.is_some()).copied();
        if let (Some(param), Some(slot)) = (&mut made.anywhere, me) {
            param.name = self.names.of(slot).to_owned();
        }
        if self.output.is_none() {
            made.body = me.and_then(|slot| self.me(slot)).into_iter().collect();
        }
        made.body.extend(self.lines(&self.body.lines));

        let result = self.raises.is_any() || self.output.is_some();
        if !ends(&self.body.lines) && (result || self.jobs.cooperative) {
            let value = if result { Expr::call("Ok", Expr::Unit) } else { Expr::Unit };
            let kind = self.returned(Some(value));
            made.body.push(self.at_hand(kind));
        }
    }

    /// The line that gives the object of a method a name of its own, where `self` does not do.
    fn me(&mut self, slot: Slot) -> Option<Stmt> {
        let itself = Expr::name("self");
        let value = match self.homes.kinds[slot] {
            _ if self.unread[slot] || self.anywhere[slot] => return None,
            Home::Value => itself.deref(),
            _ if self.names.is_this(slot) && self.is_asked_as(slot) => {
                let handle = layout::rust(&self.body.slots[slot].ty, Home::Shared);
                let another = itself.method("clone", vec![]);
                Expr::call(&format!("{handle}::from"), another).borrow()
            }
            _ if self.names.is_this(slot) => itself,
            _ => return None,
        };

        let name = self.names.of(slot).to_owned();
        let kind = StmtKind::Let { mutable: false, name, ty: None, value: Some(value) };
        Some(self.at_hand(kind))
    }

    /// Whether the object of a method goes to somebody who may take any kind of it.
    fn is_asked_as(&self, slot: Slot) -> bool {
        self.program.has_kinds(&self.body.slots[slot].ty) && is_value(&self.body.lines, slot)
    }

    /// The read guard of a cell or a name.
    pub fn reading(&self, slot: Slot) -> &'static str {
        if self.cells.contains_key(&slot) {
            "read_cell"
        } else {
            "borrow"
        }
    }

    /// Whether the name of a slot gets another value, or lets somebody change what it has.
    pub fn changes(&self, slot: Slot) -> bool {
        self.changing[slot]
    }

    /// The name of a slot.
    pub fn name(&self, slot: Slot) -> Expr {
        Expr::name(self.names.of(slot))
    }

    /// Gives a slot its value, in a new variable if it begins here.
    pub fn fill(&mut self, slot: Slot, value: Expr) -> StmtKind {
        self.gives(slot, How::First, value)
    }

    /// Gives a slot another value.
    pub fn refill(&mut self, slot: Slot, value: Expr) -> StmtKind {
        self.gives(slot, How::Again, value)
    }

    /// Gives a slot a value.
    fn gives(&mut self, slot: Slot, how: How, value: Expr) -> StmtKind {
        if !self.begins.begins_with(slot, how) {
            return StmtKind::Assign { place: self.name(slot), value };
        }
        self.declared(slot, Some(value))
    }

    /// The line in which a variable begins.
    pub(super) fn declared(&self, slot: Slot, value: Option<Expr>) -> StmtKind {
        let (mutable, name) = (self.changing[slot], self.names.of(slot).to_owned());
        StmtKind::Let { mutable, name, ty: self.type_of(slot), value }
    }

    /// A line that comes from the part of the program at hand.
    pub(super) fn at_hand(&self, kind: StmtKind) -> Stmt {
        Stmt { kind, span: self.span }
    }

    /// A call of a helper, which the file then needs.
    pub fn help(&mut self, helper: Helper, args: Vec<Expr>) -> Expr {
        self.needs(helper);
        Expr::Help { helper, args }
    }

    /// Notes a helper, and those that it needs.
    pub fn needs(&mut self, helper: Helper) {
        if self.helpers.insert(helper) {
            helper.needs().iter().for_each(|one| self.needs(*one));
        }
    }

    /// Stands for something that nothing here can write yet, and says so.
    pub fn no_rust(&mut self, what: &str) -> Expr {
        self.missing.get_or_insert_with(|| crate::diagnostics::missing(what, self.span));
        Expr::Unit
    }
}
