//! The steps of a function in the order in which they are done, and what they keep.

use crate::program::Exit;
use crate::source::Span;
use crate::steps::place::{LentBy, Place, Shape};
use crate::steps::Does;
use crate::syntax::tree::{Mode, RustLine};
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
    /// A lambda parameter has no type annotation in its declaration.
    pub lambda: bool,
    pub changes: bool,
    /// Whether it is only what is in an object that somebody lent for now, and not the object.
    pub is_view: bool,
    /// The template that it is a sequence of.
    pub sequence_of: Option<Slot>,
    /// Whether it is the thing itself, and no pointer to it.
    pub is_own: bool,
    /// Whether it is a name for what stands right inside of something else.
    pub is_part: bool,
    /// The function that gave it as a `view`.
    pub lent_by: Option<LentBy>,
}

impl Kept {
    /// A cursor that holds a borrow of a text for the entire walk.
    pub fn walks_text(&self) -> bool {
        self.kind == Kind::Walk && self.ty == Type::Str
    }
}

/// What a slot can hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Value,
    /// A temporary array of borrowed texts, used only for comparison.
    TextChoices,
    /// The sole temporary holding an iterator for a new generator expression.
    Prepared,
    /// A closure that a crate may call later.
    Retained,
    /// One of these errors.
    Error(Vec<String>),
    /// Something that gives one item after the other.
    Walk,
    /// The next character, a slice of the original text until somebody keeps it.
    Character,
    /// The temporary option that transfers a pointer out of a consuming cursor.
    Yielded,
    /// A view borrowed from a handle shared between workers.
    Reading,
    /// A record that moved to a worker with its data rather than a local handle.
    WorkerRecord,
    /// A value moved into a worker's result, even when a local name stands for it.
    Packed,
    /// A temporary borrow of a component of a worker's private result.
    Projected,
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
    /// Gives an item, and waits until somebody asks for the next one or closes the iterator.
    Suspend(Slot),
    /// A generator expression may be closed before the first item is requested.
    Begin,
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
    /// Runs these calls at the same time, one for each line, and waits for all of them.
    Together(Vec<Line>),
    /// Runs `work` for each item of `input` at the same time, and puts the results `into` a list.
    Batch { input: Slot, params: Vec<Slot>, work: Vec<Line>, into: Slot, waits: bool },
    /// Goes one of two ways.
    Choose { on: Slot, yes: Vec<Line>, no: Vec<Line> },
    /// Opens a matching value into `parts`, otherwise runs `no`.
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
    /// Nowhere: the call before it never comes back, as Rust knows, too.
    Ended,
}

/// Something new.
#[derive(Clone, Debug)]
pub enum Make {
    /// Whether the scope at hand was left by an error or a cancellation, and that error.
    Failed,
    Exception,
    Int(i64),
    Limit(crate::types::Limit),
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
    /// The fixed items of a tuple in a sequence operation.
    Fixed(Vec<Slot>),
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
        /// A move closure that is consumed by its only possible invocation.
        once: bool,
        yields: bool,
        params: Vec<Slot>,
        captures: Vec<Slot>,
        body: Vec<Line>,
        gives: Type,
    },
}

/// The lines for some errors.
#[derive(Clone, Debug)]
pub struct Caught {
    /// The error is discarded and both paths supply a value.
    pub fallback: bool,
    pub errors: Vec<String>,
    /// The concrete types of generic Rust errors reaching this handler.
    pub concrete: Vec<(String, Type)>,
    /// The slot that has the error.
    pub into: Slot,
    pub body: Vec<Line>,
}
