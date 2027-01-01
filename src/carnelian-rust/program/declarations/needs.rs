//! What a whole project needs as soon as one of its files does.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use crate::program::Program;
use crate::types::{short, Type};

/// A parameter of a function, including its defining file.
pub type CellId = (String, String, usize);

/// A collection view, where its cells are used and where one would be kept.
#[derive(Clone, Debug, Default)]
pub struct CellView {
    pub id: CellId,
    pub generic: bool,
    pub fresh: BTreeSet<usize>,
    pub items: BTreeSet<usize>,
    pub changes: BTreeSet<usize>,
    pub collections: BTreeSet<usize>,
    pub forwarded: BTreeSet<CellId>,
    pub kept: Option<(String, usize, String)>,
    /// The function and the line that is right for one kind of cells only, and why.
    pub unfit: Option<(String, usize, &'static str)>,
}

/// What a parameter loses of the things that stand right in it.
#[derive(Clone, Debug)]
pub struct Moved {
    /// Whether it may be what the parameter itself has, whatever type the argument is of.
    pub itself: bool,
    /// The types of everything that has lost some.
    pub types: Vec<Type>,
}

/// The same for the parameters of a function, by their places.
pub type MovedAt = BTreeMap<usize, Moved>;

/// Collection views indexed by function and argument position.
pub type Views = BTreeMap<String, BTreeMap<usize, CellView>>;

impl Program {
    /// A view whose cells can be data or pointers in this program. An open type is already generic.
    pub fn cell_view(&self, function: &str, at: usize) -> Option<&CellView> {
        let view = self.views.get(function)?.get(&at)?;
        (!view.generic && self.needs.cells.contains(&view.id)).then_some(view)
    }

    /// Whether this function needs to visit the cells of a view where they are.
    pub fn has_cells(&self, function: &str) -> bool {
        self.views
            .get(function)
            .is_some_and(|views| views.keys().any(|&at| self.cell_view(function, at).is_some()))
    }
}

/// What every file of a project has to bring along, because one of them uses it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    /// It asks at runtime which class an object has.
    pub tests_types: bool,
    /// Earlier errors can accompany the error of a cleanup.
    pub contexts: bool,
    /// A parse error can itself replace another error during cleanup.
    pub parse_history: bool,
    /// A parse error retains a value that belongs to its original thread.
    pub local_parse: bool,
    /// At least one module has a class that keeps earlier failures on this thread.
    pub local_history: bool,
    /// A portable error may record a local error by its name and message.
    pub recorded: bool,
    /// Async calls that can run inside a group with cooperative cancellation.
    pub cancellable: BTreeSet<String>,
    /// Waits reached through each function, including imported functions.
    pub waits: BTreeMap<String, BTreeSet<String>>,
    /// Generic callers whose arguments may outlive their calls in an iterator.
    pub retained: BTreeSet<String>,
    pub iterator_callers: BTreeMap<String, BTreeSet<String>>,
    pub copies_deeply: bool,
    /// Somebody asks for the `repr` of an error, also of one in something else, or an error says it itself.
    pub says_errors: bool,
    /// The text of an error may be empty, so a stop has to name it.
    pub silent_errors: bool,
    /// An object may be in itself.
    pub goes_round: bool,
    /// Some object is handed over, or stands somewhere, without a pointer to it.
    pub owns_objects: bool,
    /// Python has objects of it, on any of its threads.
    pub goes_to_python: bool,
    /// The types of things that stand right in something else, or are lent from there, as a program writes them.
    pub placed: BTreeSet<Type>,
    /// Those of them that something holds as its own.
    pub handed: BTreeSet<Type>,
    /// Views that receive directly stored elements at a call site.
    pub cells: BTreeSet<CellId>,
}

impl Needs {
    /// Adds every function that a cancellable one waits for.
    pub fn follow_waits(&mut self) {
        follow(&mut self.cancellable, &self.waits);
    }

    /// Adds every generic function that gives its inputs to one that keeps them in an iterator.
    pub fn follow_iterators(&mut self) {
        follow(&mut self.retained, &self.iterator_callers);
    }

    /// Adds what a file needs, and the standard modules with it.
    pub fn note(&mut self, program: &Program) {
        self.tests_types |= program.needs.tests_types;
        self.contexts |= program.needs.contexts;
        self.parse_history |= program.needs.parse_history;
        self.local_parse |= program.needs.local_parse;
        self.local_history |= program.needs.local_history;
        self.recorded |= program.needs.recorded;
        self.cancellable.extend(program.needs.cancellable.iter().cloned());
        for (name, callees) in &program.needs.waits {
            self.waits.entry(name.clone()).or_default().extend(callees.iter().cloned());
        }
        self.follow_waits();

        self.retained.extend(program.needs.retained.iter().cloned());
        for (name, callers) in &program.needs.iterator_callers {
            self.iterator_callers.entry(name.clone()).or_default().extend(callers.iter().cloned());
        }
        self.follow_iterators();

        self.copies_deeply |= program.needs.copies_deeply;
        self.goes_round |= program.needs.goes_round;
        self.says_errors |= program.needs.says_errors;
        self.silent_errors |= program.needs.silent_errors;
        self.owns_objects |= program.needs.owns_objects;
        self.goes_to_python |= program.needs.goes_to_python;
        self.placed.extend(program.needs.placed.iter().cloned());
        self.handed.extend(program.needs.handed.iter().cloned());
        self.cells.extend(program.needs.cells.iter().cloned());
        program.library.values().for_each(|one| self.note(&one.0));
    }
}

impl Needs {
    /// Whether an object of a class stands right in something else somewhere.
    pub fn places(&self, class: &str) -> bool {
        self.placed.iter().any(|one| is_class(one, class))
    }

    /// Whether something of this type stands right in something else somewhere, or is lent from there.
    pub fn has_place(&self, ty: &Type) -> bool {
        self.placed.iter().any(|one| may_be(one, ty))
    }

    /// Whether something in the project has such an object as its own, or may have one.
    pub fn hands_over(&self, class: &str) -> bool {
        self.handed.iter().any(|one| is_class(one.bare(), class))
    }
}

/// Whether a function that takes `wanted` may get something of a type that stands somewhere. An open type may be any, and a
/// class has one method for all of its type arguments.
fn may_be(placed: &Type, wanted: &Type) -> bool {
    match (placed, wanted) {
        (Type::Param(_), _) | (_, Type::Param(_)) => true,
        (Type::Class(one, _), Type::Class(other, _)) => short(one) == short(other),
        (Type::Maybe(one), Type::Maybe(other))
        | (Type::List(one), Type::List(other))
        | (Type::Set(one), Type::Set(other)) => may_be(one, other),
        (Type::Dict(key, one), Type::Dict(other_key, other)) => {
            may_be(key, other_key) && may_be(one, other)
        }
        _ => placed.to_string() == wanted.to_string(),
    }
}

/// The types of the things that a program puts right into something else. What a crate has is not one of them: a
/// function takes that as Rust does.
pub fn handed(program: &Program) -> BTreeSet<Type> {
    let found = RefCell::new(BTreeSet::new());
    let look = |ty: &Type| {
        ty.has(&|one| {
            match one {
                Type::Own(inner) if !matches!(**inner, Type::Rust(_)) => {
                    found.borrow_mut().insert((**inner).clone());
                }
                _ => {}
            }
            false
        });
    };

    for (function, _) in program.all_functions() {
        function.vars.iter().for_each(|var| look(&var.ty));
        look(&function.gives);
    }
    for class in program.classes.iter().chain(&program.others) {
        class.fields.iter().for_each(|field| look(&field.ty));
    }
    for one in program.enums.iter().chain(&program.other_enums) {
        one.variants.iter().flat_map(|one| &one.parts).for_each(|part| look(&part.ty));
    }
    program.consts.iter().for_each(|one| look(&one.value.ty));
    found.into_inner()
}

/// The same, with those that it lends from there.
pub fn placed(program: &Program) -> BTreeSet<Type> {
    let vars = program.all_functions().flat_map(|(function, _)| &function.vars);
    let lent = vars.filter(|var| (var.is_view || var.crosses) && matches!(var.ty, Type::Class(..)));
    let lent: Vec<_> = lent.map(|var| var.ty.clone()).collect();

    // What may be missing is handed on as itself where it is there.
    let mut placed = handed(program);
    let there: Vec<_> = placed.iter().map(|one| one.bare().clone()).collect();
    placed.extend(there.into_iter().chain(lent));
    let above: Vec<_> = placed.iter().flat_map(|one| above(program, one)).collect();
    placed.extend(above);
    placed
}

/// The types as which a function may get such a thing, too: those of the classes above.
fn above(program: &Program, placed: &Type) -> Vec<Type> {
    let Type::Class(name, _) = placed.bare() else { return Vec::new() };
    let all = || program.classes.iter().chain(&program.others);
    let Some(class) = all().find(|one| one.name.path == name.path) else { return Vec::new() };

    let find = |path: &str| all().find(|one| one.name.path == path);
    let classes = program.above(class).filter_map(find);
    let types = classes.map(|one| Type::Class(one.name.clone(), Vec::new()));
    types
        .map(|ty| if matches!(placed, Type::Maybe(_)) { Type::Maybe(Box::new(ty)) } else { ty })
        .collect()
}

/// Whether a type is a class with this name.
fn is_class(ty: &Type, class: &str) -> bool {
    matches!(ty, Type::Class(name, _) if short(name) == class)
}

/// Adds to `reached` everything that the `edges` lead to from there.
fn follow(reached: &mut BTreeSet<String>, edges: &BTreeMap<String, BTreeSet<String>>) {
    let mut open: Vec<_> = reached.iter().cloned().collect();
    while let Some(name) = open.pop() {
        for next in edges.get(&name).into_iter().flatten() {
            if reached.insert(next.clone()) {
                open.push(next.clone());
            }
        }
    }
}
