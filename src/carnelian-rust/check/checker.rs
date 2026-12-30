//! What the check knows while it goes through a module.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use crate::check::crates::Taken;
use crate::check::declarations::Contract;
use crate::check::failing::{Catching, Caught};
use crate::check::flow::{Binding, Entered, Loop, Mention, State};
use crate::check::near::Blueprint;
use crate::check::nearest::nearest;
use crate::check::sharing::RelinkSpec;
use crate::check::statements::Empty;
use crate::check::values::Frame;
use crate::check::views::View;
use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::Apis;
use crate::program::{
    Const, CopiedSpan, Expr, ExprKind, MethodKind, Mode, Param, Role, VarId, Variable,
};
use crate::source::{SourceFile, Span};
use crate::syntax::tree;
use crate::types::{Named, Type, TypeParam};

/// What a function takes and gives, or what a class holds.
#[derive(Clone, Default)]
pub struct Head {
    pub is_async: bool,
    pub params: Vec<Param>,
    /// The types that it leaves open.
    pub generics: Vec<TypeParam>,
    /// For a class that says itself how one is made, what that takes. The `params` are its fields.
    pub makes: Option<Box<Head>>,
    /// Whether this method is an instance method, `@staticmethod`, or `@classmethod`.
    pub method_kind: MethodKind,
    /// What a method may do with its `self`.
    pub receiver: Option<Mode>,
    /// The Rust trait that declares this method.
    pub rust_contract: Option<String>,
    /// The parameters as they were written.
    pub written: Vec<String>,
    /// For a class, the class itself.
    pub gives: Type,
    /// Whether that is a `view`.
    pub view: View,
    /// For an `own` result, what the caller gets itself, with no pointer to it.
    pub gives_own: Option<Box<Type>>,
    /// The names of the errors it may raise.
    pub raises: Vec<String>,
    pub is_class: bool,
    /// Whether the function creates a wrapper without running user code.
    pub only_wraps: bool,
    /// Whether it is a test, which is only there when tests run.
    pub is_test: bool,
    /// Whether it is a class that can be raised.
    pub is_error: bool,
}

/// The names that are known, and what is wrong so far.
#[derive(Default)]
pub struct Checker {
    pub by_steps: bool,
    /// The functions and classes of the module.
    pub heads: HashMap<String, Head>,
    pub defaults: HashMap<usize, String>,
    pub declared: HashSet<String>,
    /// The methods, by class or enum and name.
    pub methods: HashMap<(String, String), Head>,
    /// The names in the last `export` line.
    pub shown: Vec<String>,
    /// The names of the classes, which are known before their heads are.
    pub classes: HashSet<String>,
    pub class_names: HashMap<String, std::sync::Arc<crate::types::ClassName>>,
    /// The types that stand in the brackets of what is read, and those of each class.
    pub open: HashMap<String, TypeParam>,
    pub open_classes: HashMap<String, Vec<TypeParam>>,
    /// The traits, and those that each type has.
    pub traits: HashMap<String, Contract>,
    pub kept: HashMap<String, BTreeSet<String>>,
    /// Rust traits supplied by derive macros, with no handwritten implementation.
    pub derived_traits: HashMap<String, BTreeSet<String>>,
    /// The functions in other ones whose lines are read.
    pub inside: Vec<String>,
    /// The types whose `__enter__` gives the object itself, and whether that is all it does.
    pub entering: HashMap<String, bool>,
    /// The class that each class is a kind of, if it is one.
    pub parents: HashMap<String, String>,
    /// Inheritable class blueprints from other files, and pre-flattened classes of this file.
    pub blueprints: BTreeMap<String, Blueprint>,
    pub own_blueprints: Vec<tree::Class>,
    /// Classes needing `any`, record conversions, cross-file `Repr`, type tests, or Serde collections.
    pub any_classes: BTreeSet<String>,
    pub records: BTreeSet<(String, crate::stdlib::Direction)>,
    pub repr_classes: BTreeSet<String>,
    pub shown_args: BTreeSet<Type>,
    pub tests_types: bool,
    pub serde_collections: bool,
    /// Internal `super()` helper methods `(class, method)` that stay out of `Any<Class>` and exports.
    pub above_methods: HashSet<(String, String)>,
    /// Source file currently being checked.
    pub own_source: Arc<SourceFile>,
    /// Origin map for spans shifted from foreign parent classes.
    pub copied_spans: Vec<CopiedSpan>,
    /// Next unused byte offset for a shifted foreign class copy.
    pub next_copied: usize,
    /// Type aliases as written and those currently being resolved.
    pub written_types: HashMap<String, tree::TypeName>,
    pub renaming: Vec<String>,
    /// Distinct scalar types, `Copy` types, and types explicitly declaring `Eq`.
    pub distinct: HashSet<String>,
    pub copied: HashSet<String>,
    pub declared_eq: HashSet<String>,
    /// The enums as they are written, their types, and what each of their variants holds.
    pub written_enums: BTreeMap<String, tree::Enum>,
    pub unions: BTreeMap<String, (Type, Span)>,
    /// The alternatives and target of each `isinstance` test on a union.
    pub union_tests: HashMap<usize, (Vec<Type>, Type)>,
    /// Facts invalidated by the right side of a short-circuit condition.
    pub invalidated: HashMap<usize, Vec<crate::check::flow::KnownPlace>>,
    pub enums: HashMap<String, Named>,
    pub variants: HashMap<String, Vec<(String, Head)>>,
    /// The values that have a name in the whole file.
    pub consts: HashMap<String, Const>,
    /// Constants belonging to a class or an enum, keyed by `(owner, name)`.
    pub class_consts: HashMap<(String, String), Const>,
    /// The class or enum that `cls` refers to inside a `@classmethod` body.
    pub cls_owner: Option<String>,
    /// Those of them that Python may use.
    pub pythons: HashSet<String>,
    /// The classes that say by `__hash__` how a dict finds them.
    pub hashed: HashSet<String>,
    /// Those of them that are errors.
    pub errors: HashSet<String>,
    pub found: Vec<Diagnostic>,
    /// Sharing errors that can point back to the expression for a container item.
    pub item_changes: HashMap<usize, (String, String)>,
    /// The crates that the module takes names from.
    pub apis: Apis,
    /// The full name of what each name from another file means, and the types among them.
    pub near: HashMap<String, String>,
    pub near_types: HashMap<String, Type>,
    /// What each name from a crate means.
    pub taken: BTreeMap<String, Taken>,
    /// Whether the next value is gone through.
    pub is_source: bool,
    /// Whether the function being checked can wait and which call is being awaited.
    pub in_async: bool,
    pub awaiting: Option<Span>,
    /// Functions whose result may hold what they were given, keyed by class and name.
    pub keeping: HashSet<(Option<String>, String)>,
    /// Those of them where the result itself may be what was given.
    pub returning: HashSet<(Option<String>, String)>,
    /// Those that lend a list which may hold the same thing twice.
    pub doubling: HashSet<(Option<String>, String)>,
    /// Those that may put something they were given into what they change.
    pub storing: HashSet<(Option<String>, String)>,
    /// Each function that changes what it was lent, with a type of object that it changes there.
    pub changing: HashSet<((Option<String>, String), Type)>,
    pub owns_objects: bool,
    /// The fields that are `own`, by the class and the name, once somebody asked.
    pub own_fields: Option<Arc<BTreeSet<(String, String)>>>,
    pub copied_types: HashMap<(Option<String>, String), BTreeSet<String>>,
    /// The class and the name of the function that is being checked.
    pub at: (Option<String>, String),

    /// The variables of the function that is being checked.
    pub vars: Vec<Variable>,
    /// What each name means at this line.
    pub names: HashMap<String, Binding>,
    /// Names that had a value only in a block that is over.
    pub gone: HashSet<String>,
    /// The names of errors whose `except` is over.
    pub past: HashSet<String>,
    /// The names of what a `with` closed.
    pub closed: HashSet<String>,
    /// What the names meant in each block around this one, from the outside in.
    pub around: Vec<HashMap<String, Binding>>,
    /// What else is known at this line.
    pub state: State,
    /// Where this line begins.
    pub line: usize,
    pub discarded: Option<Span>,
    /// Every name that the function looks at.
    pub mentions: Vec<Mention>,
    /// Every name that means what a `with` holds, where it gets that.
    pub entered: Vec<Entered>,
    /// Whether the function is a test.
    pub is_in_test: bool,
    /// The value behind the `with` at hand.
    pub with_value: Span,
    /// How many blocks are around this line.
    pub depth: usize,
    /// The loops around this line, from the outside in.
    pub loops: Vec<Loop>,

    /// The names that mean what another name means, or a part of it.
    pub aliases: Vec<Binding>,
    /// Where names stand that need a variable of their own.
    pub apart: HashSet<usize>,
    /// The type learned for each local empty collection, by declaration site.
    pub empty: HashMap<usize, Empty>,
    /// The names that have to mean the place itself, because something changes there, by where they stand.
    pub in_place: HashSet<usize>,
    /// The names that mean a part of what the function only reads, by where they stand.
    pub parts: HashSet<usize>,
    /// Sites of locals promoted to reborrowed mutable cursors (`&mut T`).
    pub cursors: HashSet<usize>,
    /// In-place linked-list relinking loops discovered in this function.
    pub relinks: Vec<RelinkSpec>,
    /// Whether the function has to be checked again, because of what was found out on the way.
    pub again: bool,

    /// What the function has to give.
    pub gives: Type,
    /// Whether the function at hand gives a `view`.
    pub view: View,
    /// The errors it may raise.
    pub raises: Vec<String>,
    /// What `or raise` and `or stop` around the value at hand say, from the outside in.
    pub rescues: Vec<Frame>,
    /// Every `try` around the line at hand, from the outside in, and how many the function has so far.
    pub tries: Vec<Catching>,
    pub number_of_tries: usize,
    /// The errors that the `except` around the line at hand are for.
    pub caught: Vec<Caught>,
    /// The first variable of the function in a function that is read. Those before it are not its own.
    pub sealed: Option<usize>,
    /// Where the first `return` of such a function stands, and what that gives.
    pub guessed: Option<(Span, Type)>,
    /// The variables that the loops at hand change while they go on, each with its name.
    pub held: Vec<VarId>,
    /// Where a value of a crate is given away that nobody can copy.
    pub handed_on: HashSet<usize>,
    /// The parameters of functions in this one that have no type, by the variable of such a function.
    /// The optional span is set for an assigned `lambda`, so an unused one keeps its `lambda` message.
    pub left_out: HashMap<VarId, (Vec<tree::Name>, Option<Span>)>,
    /// The type of such a parameter, by its place, as soon as a use of the function told it.
    pub told: HashMap<usize, Type>,
    /// Whether the next object that is made stands behind a `raise`.
    pub is_raising: bool,
}

impl Checker {
    /// Notes a mistake without a repair.
    pub fn wrong(&mut self, kind: Kind, span: Span, message: impl Into<String>) {
        self.found.push(Diagnostic::new(kind, span, message));
    }

    /// Whether something is noted already that is wrong in this part.
    pub fn is_said(&self, span: Span) -> bool {
        self.found.iter().any(|one| span.start <= one.span.start && one.span.end <= span.end)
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
        if matches!(value.kind, ExprKind::Local(_) | ExprKind::Int(_)) {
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
