//! What a step can do with what is in the slots.

use crate::imports::Shape;
use crate::program::{Iteration, RustCall, Spec};
use crate::steps::Seen;
use crate::syntax::tree::{Comparison, Op};
use crate::types::builtins::{Function, Method};
use crate::types::Type;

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
    /// A constant of the class that the object has. `class` is that of its type.
    OfClass {
        class: String,
        name: String,
        lazy: bool,
    },
    /// A `@staticmethod` or `@classmethod`.
    Static {
        class: String,
        /// Whether the class is that of the object which comes last.
        by_object: bool,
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
    /// A prepared async call handed to a Rust consumer before polling it.
    Deferred(Box<Does>, Vec<(usize, bool)>, Vec<usize>),
    /// Makes an object the way its class says. It says itself what the fields at `left_out` are.
    New {
        class: String,
        left_out: Vec<usize>,
    },
    /// Argument positions the callback can change. The function itself comes first.
    Value(Vec<usize>),
    /// Something of a crate. The object comes first, if there is one.
    Crate(Box<RustCall>),
    Iterate(Iteration),
    Builtin(Function),
    /// The first worker and caller start sharing an immutable owner.
    SharedOwner,
    /// A private pointer to the same immutable contents.
    AnotherReader,
    /// The data behind a reader's pointer, borrowed for its lifetime.
    ReadShared,
    /// The caller's data after every reader has exited.
    AfterReaders,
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
    /// A running sum and its compensation.
    AddFloat,
    TotalFloat,
    /// From one place to another. A slot is there only for the ends that the program writes.
    Slice {
        has: [bool; 3],
    },
    /// A text from pieces: what stands there, or the next value in the way it says.
    Format(Vec<Result<String, Spec>>),
    /// Checks a width or precision before computing the next expression.
    FormatSize {
        width: bool,
    },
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
    Count,
    /// Stops the program unless a list has so many.
    HasCount(usize),
    /// The numbers from one to another, or the same from the last to the first.
    Range {
        is_back: bool,
    },
    /// The next item, or `None` behind the last. An item may carry an error.
    Next {
        item: Option<Box<Shape>>,
        fails: bool,
    },
    /// The way through a dict or a set.
    Walk,
    /// A dictionary cursor starting at the last entry.
    WalkBack,
    /// The next entry on this way, or `None` behind the last. The program stops if one came or went.
    Entry(Seen),
}
