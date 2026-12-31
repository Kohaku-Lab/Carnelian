//! What a function does, as steps in the order in which they are done.

use crate::program::{Exit, RustCall, Spec};
use crate::source::Span;
use crate::steps::place::{LentBy, Place, Seen, Shape};
use crate::steps::Caught;
use crate::syntax::tree::{Comparison, Mode, Op, RustLine};
use crate::types::builtins::{Function, Method};
use crate::types::Type;

/// A variable, or a value that is kept until it is used, by its number.
pub type Slot = usize;

/// The steps of a function, and what they keep.
#[derive(Clone, Debug, Default)]
pub struct Body {
    pub slots: Vec<Kept>,
    pub lines: Vec<Line>,
}

/// What a slot is there for.
#[derive(Clone, Debug)]
pub struct Kept {
    /// The name that the program gives it. What has none gets one when it is written.
    pub name: Option<String>,
    pub ty: Type,
    pub kind: Kind,
    /// Where its name stands in the program.
    pub site: usize,
    /// Whether the caller gave it, and what the first line says about that.
    pub given: Option<Mode>,
    /// Whether it gets another value after its first one.
    pub changes: bool,
    /// Whether it is only what is in an object that somebody lent for now, and not the object.
    pub is_view: bool,
    pub sequence_of: Option<Slot>,
    /// Whether it is the thing itself, and no pointer to it.
    pub is_own: bool,
    /// Whether it is a name for what stands right inside of something else.
    pub is_part: bool,
    /// The function that gave it as a `view`.
    pub lent_by: Option<LentBy>,
}

/// What a slot can hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Value,
    /// A closure that a crate may call later.
    Retained,
    /// One of these errors.
    Error(Vec<String>),
    /// Something that gives one item after the other.
    Walk,
}

/// A step, and the part of the program that it comes from.
#[derive(Clone, Debug)]
pub struct Line {
    /// Its place among all lines of the function, once they are all written.
    pub number: usize,
    pub step: Step,
    pub span: Span,
}

/// One step. Everything that it looks at is in a slot already.
#[derive(Clone, Debug)]
pub enum Step {
    /// Makes something new.
    Make { into: Slot, what: Make },
    /// Lets a slot be what is at a place. That is the same object, not another one.
    Name { into: Slot, place: Place },
    /// Lets a place be what is in a slot.
    Put { place: Place, from: Slot },
    /// Does one thing with what is in the slots.
    Call { into: Option<Slot>, does: Does, args: Vec<Slot> },
    /// The same where it may fail. The error is in `error` while the lines of `failed` run.
    Try { into: Option<Slot>, does: Does, args: Vec<Slot>, error: Slot, failed: Vec<Line> },
    /// Starts all the prepared calls, joins every one, then handles results in source order.
    Together(Vec<Line>),
    /// Admits prepared bindings in order until a failure, collecting results in input order.
    Batch { input: Slot, params: Vec<Slot>, work: Vec<Line>, into: Slot, waits: bool },
    /// Goes one of two ways.
    Choose { on: Slot, yes: Vec<Line>, no: Vec<Line> },
    /// Goes on when a value is made like `shape`, whose parts are in the slots `parts` then, and through
    /// `no` when it is not.
    Open { on: Slot, shape: Shape, parts: Vec<Option<Slot>>, no: Vec<Line> },
    /// Goes on until something leaves it.
    Loop { way: usize, body: Vec<Line> },
    /// The lines `body`, and `closes` on every way out of them.
    Scope { way: usize, body: Vec<Line>, closes: Vec<Line> },
    /// The lines `body`. An error that leaves for the `try` with this number goes on in one of `handlers`.
    Catch { number: usize, body: Vec<Line>, handlers: Vec<Caught> },
    /// Goes away from here, with a value if that way takes one.
    Leave { to: Way, with: Option<Slot> },
    /// Lines that the user wrote in Rust.
    Rust(Vec<RustLine>),
}

/// Where to go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Behind the loop or the scope with this number.
    Behind(usize),
    /// The next round of the loop with this number.
    Again(usize),
    /// The caller, who gets a value.
    Caller,
    /// The caller or a `try`, who gets an error.
    Failed(Exit),
    /// The enclosing group cancelled a pending wait. No handler catches it.
    Cancelled,
    /// Nowhere: the program ends and says the line. What is in the slot is the reason, if there is one.
    Stop,
    /// Nowhere: nothing ever comes here.
    Never,
}

/// Something new.
#[derive(Clone, Debug)]
pub enum Make {
    /// Whether this scope is failing or cancelled, and the error it passes, if any.
    Failed,
    Exception,
    Int(i64),
    /// The digits and the base of a number beyond the range of int.
    BigInt(String, u32),
    Float(f64),
    Bool(bool),
    Text(String),
    /// What stands in this part of the program, as a text.
    Written(Span),
    Bytes(Vec<u8>),
    Nothing,
    /// A value that the file, a class or an enum gives a name.
    Const {
        of: Option<String>,
        name: String,
        lazy: bool,
    },
    Some(Slot),
    Tuple(Vec<Slot>),
    List(Vec<Slot>),
    Set(Vec<Slot>),
    Dict(Vec<(Slot, Slot)>),
    /// An object of a class in its `__init__`, with a value for each field.
    Object {
        class: String,
        fields: Vec<Slot>,
    },
    /// One of an enum, with a value for each part.
    Variant {
        of: String,
        name: String,
        parts: Vec<Slot>,
    },
    /// A function that looks at the slots around it.
    Closure {
        params: Vec<Slot>,
        captures: Vec<Slot>,
        body: Vec<Line>,
        gives: Type,
    },
}

/// The one thing that a call does.
#[derive(Clone, Debug)]
pub enum Does {
    Function {
        name: String,
        types: Vec<Type>,
        /// The arguments taken as type parameters even when the caller knows their type.
        open: Vec<usize>,
        /// The slots, by their places, that it says it changes.
        changes: Vec<usize>,
        /// Those that are only lent to it while it runs.
        views: Vec<usize>,
    },
    /// A method of a class of the program. The object comes first.
    Method {
        class: String,
        name: String,
        types: Vec<Type>,
        open: Vec<usize>,
        changes: Vec<usize>,
        views: Vec<usize>,
    },
    /// A `@staticmethod` or `@classmethod`.
    Static {
        class: String,
        /// What the open types of the class are.
        class_types: Vec<Type>,
        name: String,
        types: Vec<Type>,
        open: Vec<usize>,
        changes: Vec<usize>,
        views: Vec<usize>,
    },
    /// The same for one that has to be waited for. Others may run meanwhile, so nothing is held.
    Await(Box<Does>),
    /// Makes an object the way its class says. It says itself what the fields at `left_out` are.
    New {
        class: String,
        left_out: Vec<usize>,
    },
    /// A function that is a value, which comes first.
    Value,
    /// Something of a crate. The object comes first, if there is one.
    Crate(Box<RustCall>),
    Builtin(Function),
    /// The number returned by `__hash__`, with the reserved value -1 replaced.
    HashOwn,
    /// A method of the language. What it belongs to comes first.
    Part(Method),
    Compute(Op),
    Negate,
    Compare(Comparison),
    Not,
    /// Whether a value counts as true.
    Truth,
    /// The value as the type of the slot that it goes into. The program stops when it does not fit.
    As,
    IsNone {
        is_not: bool,
    },
    IsVariant(String),
    IsInstance(Type),
    /// Two lists or texts, one behind the other.
    Join,
    /// A list or a text, several times.
    Repeat,
    Contains,
    /// From one place to another. A slot is there only for the ends that the program writes.
    Slice {
        has: [bool; 3],
    },
    /// A text from pieces: what stands there, or the next value in the way it says.
    Format(Vec<Result<String, Spec>>),
    /// Named arguments from dicts, without the names that are taken.
    Options(Vec<String>),
    /// Takes an entry out of a dict, or an item out of a list.
    Delete,
    /// Ends a name for what stands inside of something else.
    LetGo,
    /// Lets two items of a list change places.
    Swap,
    /// Takes a stretch out of a list, or puts what is in the second slot there. The ends come last.
    DeleteSlice {
        has: [bool; 3],
    },
    PutSlice {
        has: [bool; 3],
    },
    /// The same thing, which nobody else may change, or see, for as long as the result is needed.
    Looks(bool),
    /// The thing itself, for somebody who has it alone from now on.
    HandsOver,
    /// A thing that came by itself, or that is lent, for everybody here to share and to name its parts.
    Holds,
    /// An error with the one that came before it as its cause.
    Because,
    /// What an error says.
    Says,
    /// Brings a list into order, by a list of keys if there is one, and backwards if the last value says so.
    Order {
        by_keys: bool,
        has_reverse: bool,
    },
    /// The number of the item that comes before all others in a list, or behind them.
    Best {
        is_last: bool,
    },
    /// The better of the current winner and this key and position.
    Consider {
        is_last: bool,
    },
    /// The winner's position, stopping if there were no candidates.
    Winner,
    /// Moves all items of a list into another one, which has to be empty.
    MovesAll,
    /// What is in something now, as a new list.
    Items,
    /// How many items a list has.
    Count,
    /// Stops the program unless a list has so many.
    HasCount(usize),
    /// The numbers from one to another, or the same from the last to the first.
    Range {
        is_back: bool,
    },
    /// The next item, or `None` behind the last. An item may carry an error.
    Next {
        item: Option<Box<crate::imports::Shape>>,
        fails: bool,
    },
    /// The way through a dict or a set.
    Walk,
    /// The next entry on this way, or `None` behind the last. The program stops if one came or went.
    Entry(Seen),
}
