//! What is known while a program is lowered.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::check::methods_name;
use crate::lower::declarations::classes::{boxed_info, BoxedInfo};
use crate::lower::errors::set_names;
use crate::lower::failing::{AtLast, Looping, Trying};
use crate::lower::forms::{Copy, Expr, Helper, LineAt, Scan, StmtKind};
use crate::lower::named::variants_of;
use crate::lower::names::{choose, const_name, type_name, RustKind};
use crate::lower::plan::Plan;
use crate::lower::python::long_ones;
use crate::lower::values::{Lowered, Rep};
use crate::program::{self, Class, CopiedSpan, Param, Program, VarId};
use crate::source::{SourceFile, Span};
use crate::types::Type;

/// A variable or field chain bound to a Rust local inside an `if let` or `let ... else`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AskedPlace {
    pub var: VarId,
    pub fields: Vec<String>,
}

/// Extracts `AskedPlace` from a variable or field chain, ignoring `Known` wrappers.
pub fn asked_place(expr: &program::Expr) -> Option<AskedPlace> {
    match &expr.kind {
        program::ExprKind::Local(var) => Some(AskedPlace { var: *var, fields: Vec::new() }),
        program::ExprKind::Field { of, name } => {
            let mut place = asked_place(of)?;
            place.fields.push(name.clone());
            Some(place)
        }
        program::ExprKind::Known(inner) => asked_place(inner),
        _ => None,
    }
}

/// What the lowering knows while it goes through a program.
pub struct Lowerer<'a> {
    pub file: &'a SourceFile,
    /// Whether nobody keeps that file, so that no message may name it.
    pub stands_alone: bool,
    /// The helpers the program needs so far.
    pub helpers: BTreeSet<Helper>,
    /// What is known about the function at hand.
    pub plan: Plan,
    /// How each of its variables is held.
    pub reps: Vec<Rep>,
    /// The type of each of them.
    pub types: Vec<Type>,
    /// Those that are references to something small.
    pub derefs: HashSet<VarId>,
    /// Variables or field chains currently bound to a Rust local for their non-`None` value.
    pub asked: HashMap<AskedPlace, (String, Rep)>,
    /// The functions that take long.
    pub long: BTreeSet<String>,
    /// The lines that the loop at hand has to begin with.
    pub first: Vec<StmtKind>,
    /// The type of what the function raises, if it raises something.
    pub raises: Option<String>,
    /// The type of what the function gives, with its errors.
    pub result: Option<String>,
    /// Whether that type is for several errors.
    pub raises_several: bool,
    /// Whether the function gives a list of what it lends, or one such value, if it lends something.
    pub lends: Option<bool>,
    /// The path of each type of a crate that has a name in the program.
    pub imports: BTreeMap<String, String>,
    /// The constants of the file in Rust. Locals and patterns avoid them.
    pub consts: HashSet<String>,
    /// The names of the fields of each class, and the places of those that are none of what makes one.
    pub field_names: HashMap<String, Vec<String>>,
    pub hidden: HashMap<String, Vec<usize>>,
    /// The traits of other files that methods belong to, and those that this file calls.
    pub brought: BTreeMap<(String, String), String>,
    pub uses: BTreeSet<String>,
    /// The traits for the methods that a type gets which is not of this file.
    pub far: HashMap<(String, String), String>,
    /// Whether a function writes values of a type that is chosen later.
    pub has_open_text: bool,
    /// The types of the fields of each class, and which fields are stored as `Option<Box<T>>`.
    pub fields: HashMap<String, Vec<Type>>,
    pub boxed: BoxedInfo,
    /// The parts of each variant of an enum, by the names of both.
    pub variants: HashMap<(String, String), Vec<program::Param>>,
    /// The classes that are errors.
    pub errors: HashSet<String>,
    /// The methods of the classes above each class that belong to no trait of the program.
    pub above: HashMap<String, BTreeSet<String>>,
    /// The classes and enums that the program writes as text.
    pub shown: BTreeSet<String>,
    /// The new types that it writes as text.
    pub shown_distinct: BTreeSet<String>,
    /// The types for the errors of the functions that raise several, by the names of these.
    pub sets: HashMap<String, String>,
    /// The functions with several errors that are passed on, with these errors, and the types they
    /// turn into.
    pub conversions: BTreeSet<((String, Vec<String>), String)>,
    /// The types that other files have for a text which is no number, and that become the one of this file.
    pub parses: BTreeSet<String>,

    /// Every `try` around the line at hand, the lines behind each `finally` around it, and the loops.
    pub tries: Vec<Trying>,
    pub at_last: Vec<AtLast>,
    pub loops: Vec<Looping>,
    /// How many blocks with a label are around it, and how many loops the function has so far.
    pub blocks: usize,
    pub count_of_loops: usize,
    /// Variables that get their first value in the line that is written now.
    pub unset: Vec<VarId>,
    /// What the error of each `except` around is called.
    pub causes: Vec<String>,

    /// The types with methods that a trait asks for, the traits themselves, and classes with others of their kind.
    pub has_traits: HashSet<String>,

    /// A value that is known by now, by where it is in memory, and what stands for it.
    pub instead: Option<(usize, Lowered)>,

    /// What was copied so far, text indices that walk from the start, and how often the program asked for it.
    pub copies: Vec<Copy>,
    pub scans: Vec<Scan>,
    pub clones: usize,
    /// Shifted span ranges for code copied from ancestor classes in other files.
    pub copied: Vec<CopiedSpan>,
}

impl<'a> Lowerer<'a> {
    /// Resolves a span to its original source file and span, accounting for copied ancestor methods.
    pub fn resolve_span(&self, span: Span) -> (&SourceFile, Span) {
        self.copied.iter().find_map(|entry| entry.resolve(span)).unwrap_or((self.file, span))
    }

    /// Where a runtime stop at `span` points, for a helper call.
    pub fn line(&self, span: Span) -> Expr {
        if self.stands_alone {
            return Expr::Line(None);
        }
        let (file, orig) = self.resolve_span(span);
        let line = file.place(orig.start).line;
        if self.copied.iter().any(|entry| entry.has_foreign(&self.file.name)) {
            return Expr::Line(Some(LineAt::From(file.name.clone(), line)));
        }
        Expr::Line(Some(LineAt::Same(line)))
    }

    /// Whether `class.field` is stored as `Option<Box<T>>` in Rust.
    pub fn field_is_boxed(&self, class: &str, field: &str) -> bool {
        self.boxed.fields.get(class).is_some_and(|set| set.contains(field))
    }

    /// Whether `expr` is a direct access to a boxed `Option<Box<T>>` field.
    pub fn is_boxed_field(&self, expr: &program::Expr) -> bool {
        match &expr.kind {
            program::ExprKind::Field { of, name } => {
                of.ty.bare().key().is_some_and(|class| self.field_is_boxed(class, name))
            }
            _ => false,
        }
    }

    /// Whether `expr` accesses a field of a class that implements `Drop` (so Rust forbids moves).
    pub fn is_drop_field(&self, expr: &program::Expr) -> bool {
        match &expr.kind {
            program::ExprKind::Field { of, .. } => {
                of.ty.bare().key().is_some_and(|class| self.boxed.drops.contains(class))
            }
            _ => false,
        }
    }

    /// The Rust name for a local variable or parameter, avoiding any file constant.
    pub fn local_name(&self, text: &str) -> String {
        choose(text, RustKind::Local, &self.consts)
    }

    /// The Rust name for a field of `of`, escaping `cause` on error classes.
    pub fn field_of(&self, of: &program::Expr, field: &str) -> String {
        let is_error = of.ty.bare().key().is_some_and(|c| self.errors.contains(c));
        crate::lower::names::field_name(field, is_error)
    }

    /// What is known before the first line of a program.
    pub fn new(program: &Program, file: &'a SourceFile, stands_alone: bool) -> Self {
        Self {
            file,
            stands_alone,
            helpers: BTreeSet::new(),
            plan: Plan::default(),
            reps: Vec::new(),
            types: Vec::new(),
            derefs: HashSet::new(),
            asked: HashMap::new(),
            raises: None,
            result: None,

            first: Vec::new(),
            long: long_ones(program),
            raises_several: false,
            lends: None,
            imports: program.imports.clone(),
            consts: program.consts.iter().map(|one| const_name(&one.name)).collect(),
            field_names: of_fields(program, |field| field.name.clone()),
            hidden: classes(program).map(|one| (one.name.clone(), one.hidden())).collect(),
            brought: program.brought.clone(),
            uses: BTreeSet::new(),
            far: far(program),
            has_open_text: writes_open_text(program),

            fields: of_fields(program, |field| field.ty.clone()),
            boxed: boxed_info(program),
            variants: variants_of(program).into_iter().collect(),
            errors: classes(program).filter(|c| c.is_error).map(|c| c.name.clone()).collect(),
            above: classes(program).map(|one| (one.name.clone(), above(program, one))).collect(),
            shown: BTreeSet::new(),
            shown_distinct: BTreeSet::new(),
            sets: set_names(program).into_iter().chain(program.sets.clone()).collect(),
            conversions: BTreeSet::new(),
            parses: BTreeSet::new(),
            tries: Vec::new(),
            at_last: Vec::new(),

            loops: Vec::new(),
            blocks: 0,
            count_of_loops: 0,
            unset: Vec::new(),
            causes: Vec::new(),
            has_traits: with_traits(program),
            instead: None,
            copies: Vec::new(),
            scans: Vec::new(),
            clones: 0,
            copied: program.copied.clone(),
        }
    }
}

/// Whether any generic function in `program` writes values of a type parameter as text.
fn writes_open_text(program: &Program) -> bool {
    program.all_functions().any(|(one, _)| one.generics.iter().any(|one| one.can.text))
}

/// The classes of a file, and those that it knows from others.
fn classes(program: &Program) -> impl Iterator<Item = &Class> {
    program.classes.iter().chain(&program.others)
}

/// The names of the methods without a trait that the classes above this one have.
fn above(program: &Program, class: &Class) -> BTreeSet<String> {
    let Some(parent) = class.parent.as_ref() else { return BTreeSet::new() };
    let Some(one) = classes(program).find(|one| one.name == *parent) else {
        return BTreeSet::new();
    };
    let own = one.methods.iter().filter(|method| method.contract.is_none());
    own.map(|method| method.name.clone()).chain(above(program, one)).collect()
}

/// Something about each field of each class.
fn of_fields<T>(program: &Program, what: impl Fn(&Param) -> T) -> HashMap<String, Vec<T>> {
    classes(program).map(|c| (c.name.clone(), c.fields.iter().map(&what).collect())).collect()
}

/// The trait of each method that a type of the language or of a crate gets, by its key and its name.
fn far(program: &Program) -> HashMap<(String, String), String> {
    let near = program.brought.iter().filter(|((of, _), _)| of.starts_with("::"));
    let near = near.map(|(key, of)| (key.clone(), type_name(of)));

    let own = program.added.iter().flat_map(|one| {
        let name = one.contract.as_deref().map_or_else(|| methods_name(&one.key), type_name);
        one.methods.iter().map(move |method| ((one.key.clone(), method.name.clone()), name.clone()))
    });
    near.chain(own).collect()
}

/// The names of all types whose methods stand in a trait, too.
fn with_traits(program: &Program) -> HashSet<String> {
    let mut found: HashSet<String> = program.any_classes.iter().cloned().collect();
    for one in &program.classes {
        if !one.kept.is_empty() {
            found.insert(one.name.clone());
        }
        if one.parent.is_some() {
            found.insert(one.name.clone());
        }

        let mut parent = one.parent.as_deref();
        while let Some(name) = parent {
            found.insert(name.to_owned());
            parent = classes(program)
                .find(|class| class.name == name)
                .and_then(|class| class.parent.as_deref());
        }
    }

    found.extend(program.traits.iter().map(|one| one.name.clone()));
    found.extend(program.added.iter().map(|one| one.key.clone()));
    found
}
