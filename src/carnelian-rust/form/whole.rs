//! A whole file: its declarations, with the lines of every function and the value of every constant.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use crate::diagnostics::Diagnostic;
use crate::form::declarations::{self, Errors};
use crate::form::detached::detached;
use crate::form::nicer::Nicer;
use crate::form::plain::{still_there, Places, Plain};
use crate::form::questions::{temporary, Known};
use crate::form::rust::{self, Expr, Helper, StmtKind};
use crate::form::updates::Updates;
use crate::homes::{effects, homes, name_of, with_edits, AllEffects, Reach};
use crate::layout;
use crate::program::{self, Function, Program, Variable};
use crate::source::SourceFile;
use crate::steps::{for_views, gives_own, steps, Body};

/// What everything in a file needs to know about the program.
struct Whole<'a> {
    program: &'a Program,
    missing: RefCell<Vec<Diagnostic>>,
    places: Places<'a>,
    reach: Reach,
    effects: AllEffects,
    readers: crate::form::tidy::Readers,
    errors: Errors,
    nicer: Nicer,
    /// The errors of other files that become a `ParseError` of this one.
    parses: RefCell<BTreeSet<String>>,
    /// What the lines copy, how often they ask for that, and where they look for a character.
    copies: RefCell<Vec<rust::Copy>>,
    clones: Cell<usize>,
    scans: RefCell<Vec<rust::Scan>>,
    indexed: RefCell<Vec<crate::source::Span>>,
    /// Whether a function goes to things that stand right inside of others.
    names_parts: Cell<bool>,
}

/// The inputs which have to outlive a Python array loan.
fn array_copies(program: &Program, copies: &mut Vec<rust::Copy>) {
    for one in &program.functions {
        let Some(plan) = program.buffers.get(&one.name) else { continue };
        for (&at, (_, access)) in &plan.inputs {
            if !matches!(access, program::BufferAccess::Copy) {
                continue;
            }

            let param = &one.params[at];
            copies.push(rust::Copy {
                span: param.span.unwrap_or(one.span),
                ty: param.ty.clone(),
                why: rust::Why::PythonArray { owned: param.mode == program::Mode::Take },
                is_repeated: false,
            });
        }
    }
}

/// The Rust of a program that is one file, or one of several.
pub fn module(program: &Program, file: &SourceFile, stands_alone: bool) -> rust::Module {
    module_with_defaults(program, file, stands_alone).0
}

/// The Rust module and the default expressions needed by its Python binding.
pub fn module_with_defaults(
    program: &Program,
    file: &SourceFile,
    stands_alone: bool,
) -> (rust::Module, BTreeMap<usize, Expr>) {
    let whole = Whole::of(program, file, stands_alone);

    let mut module = declarations::module(
        program,
        file,
        stands_alone,
        |one, class, made, helpers, shown| shown.extend(whole.body(one, class, made, helpers)),
        |value, vars, helpers| whole.value(value, vars, helpers),
        |standard, source| module(standard, source, stands_alone),
    );

    let defaults = declarations::defaults(program, &mut module.asked, |value, vars, helpers| {
        whole.value(value, vars, helpers)
    });
    module.helpers.extend(&module.asked);
    if program.needs.goes_to_python && module.helpers.contains(&Helper::ParseError) {
        module.asked.insert(Helper::ParseError);
    }

    whole.readers.install(&mut module);
    module.missing = whole.missing.take();
    module.jobs.clone_from(&program.jobs);
    let cost =
        "repeated text slices: first non-ASCII slice builds an index (one usize per character)";
    module.jobs.extend(whole.indexed.take().into_iter().map(|span| (span, cost.into())));

    let adapters = program.all_functions().flat_map(|(f, _)| &f.vars).filter(|v| v.adapter);
    for var in adapters {
        let span = crate::source::Span::new(var.site, var.site);
        module
            .jobs
            .push((span, "one callback wrapper to borrow a mutable argument for reading".into()));
    }

    module.parses = whole.parses.take().into_iter().collect();
    whole.errors.conversions(&mut module.error_sets);
    (module.copies, module.scans) = (whole.copies.take(), whole.scans.take());
    if program.needs.goes_to_python {
        array_copies(program, &mut module.copies);
    }

    module.copies.sort_by_key(|one| one.span.start);
    module.clones = whole.clones.get();
    if whole.names_parts.get() && !module.uses.iter().any(|one| one == layout::PARTS) {
        module.uses.push(layout::PARTS.to_owned());
    }
    module.detached = detached(program, file, stands_alone);
    (module, defaults)
}

impl<'a> Whole<'a> {
    /// What the functions of a file have to know of the whole of it.
    fn of(program: &'a Program, file: &'a SourceFile, stands_alone: bool) -> Self {
        let reach = Reach::new(program);

        let bodies: Vec<(String, Body)> = program
            .all_functions()
            .filter_map(|(one, class)| Some((name_of(&one.name, class), steps(one).ok()?)))
            .collect();

        let effects = effects(&bodies, &reach);
        let places = Places { file, copied: &program.copied, stands_alone };
        Self {
            program,
            places,
            reach,
            effects,
            readers: Default::default(),
            errors: Errors::new(program),
            missing: RefCell::default(),

            parses: RefCell::default(),
            copies: RefCell::default(),
            clones: Cell::new(0),
            scans: RefCell::default(),
            indexed: RefCell::default(),
            nicer: Nicer::chosen(),
            names_parts: Cell::new(false),
        }
    }

    /// Writes the lines of a function into its head.
    fn body(
        &self,
        function: &Function,
        class: Option<&str>,
        made: &mut rust::Function,

        helpers: &mut BTreeSet<Helper>,
    ) -> BTreeSet<String> {
        let called = name_of(&function.name, class);
        let mixed = self.program.has_cells(&called);
        let body = match for_views(function, mixed) {
            Ok(body) => body,
            Err(missing) => {
                let issues =
                    missing.into_iter().map(|one| crate::diagnostics::missing(one.what, one.span));
                self.missing.borrow_mut().extend(issues);
                return BTreeSet::new();
            }
        };

        let decide = if self.nicer.updates { with_edits } else { homes };
        let homes = decide(&body, &self.reach, &self.effects);
        let mut plain = Plain::new(
            self.program,
            (function, class),
            (&body, &homes, &self.reach),
            (&self.errors, self.places),
            helpers,
        );

        plain.slices = self.program.buffers.get(&called).filter(|plan| plan.entry == made.name);
        plain.sources = self.nicer.sources(&body, &homes);
        self.readers.prepare(&mut plain);
        plain.sorts = self.nicer.sorts;
        plain.cases = self.nicer.cases;
        plain.questions = self.nicer.questions;
        if self.nicer.updates {
            plain.updates = Updates::new(&body, &homes);
        }

        plain.write(made);
        if let Some(problem) = plain.missing.take() {
            self.missing.borrow_mut().push(problem);
            return BTreeSet::new();
        }

        self.parses.borrow_mut().append(&mut plain.parses);
        if !plain.cells.is_empty() || body.slots.iter().any(|kept| kept.ty.has_own_parts()) {
            self.names_parts.set(true);
        }

        self.shorten(&mut plain, made, function, class);

        self.record(&mut plain, made);
        plain.shown_types
    }

    /// Record costs once per source function, not once per entry point.
    fn record(&self, plain: &mut Plain<'_>, made: &mut rust::Function) {
        if plain.slices.is_some() {
            return;
        }
        let copies = std::mem::take(&mut plain.told.copies);
        self.copies.borrow_mut().extend(still_there(copies, made, self.places));
        self.scans.borrow_mut().append(&mut plain.told.scans);
        self.indexed.borrow_mut().append(&mut plain.told.indexed);
        self.clones.set(self.clones.get() + plain.told.clones);
    }

    /// The shorter forms enabled for this body.
    fn shorten(
        &self,
        plain: &mut Plain,
        made: &mut rust::Function,
        function: &Function,
        class: Option<&str>,
    ) {
        let temporary = temporary(plain);
        let known = Known::new(plain);
        self.nicer.lines(&mut made.body, &temporary, &known, self.places, plain, function);
        if self.nicer.borrows {
            self.readers.keep(self.program, function, class, plain.body, made);
        }
    }

    /// The value of a constant or of a parameter that is left out: that of a function which only gives it.
    fn value(
        &self,
        value: &program::Expr,
        vars: &[Variable],
        helpers: &mut BTreeSet<Helper>,
    ) -> Expr {
        let gives = program::Stmt {
            kind: program::StmtKind::Return(Some(value.clone())),
            span: value.span,
        };

        let function = Function {
            vars: vars.to_vec(),
            gives: value.ty.clone(),
            gives_own: gives_own(value).map(Box::new),
            body: vec![gives],
            span: value.span,
            ..Function::default()
        };

        let mut made = rust::Function::default();
        self.body(&function, None, &mut made, helpers);

        match made.body.as_slice() {
            [rust::Stmt { kind: StmtKind::Last(one) | StmtKind::Return(Some(one)), .. }] => {
                one.clone()
            }

            _ => {
                let gives = Some(declarations::given(&function));
                let function = Expr::Function { params: Vec::new(), gives, body: made.body };
                Expr::Invoke { function: Box::new(function), args: Vec::new() }
            }
        }
    }
}
