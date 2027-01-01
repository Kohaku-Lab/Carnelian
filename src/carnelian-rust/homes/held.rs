//! How each thing of a function is had, and how it goes on each time that a step uses it.

use crate::contracts::Use;
use crate::steps::Slot;

/// What a borrow leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// The pointer that somebody else has.
    Pointer,
    /// What is behind it.
    Data,
}

/// How a slot has its thing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// A value that never changes.
    Value,
    /// One of the pointers to an object. This is what nobody said and nothing shows otherwise.
    #[default]
    Shared,
    /// Borrowed to look at.
    View(Layer),
    /// Borrowed to change, by nobody else meanwhile.
    Change(Layer),
    /// The thing itself.
    Own,
    /// A name for something that stands right inside of another thing, which knows of the name.
    Item,
}

/// How a slot is given to a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// Borrowed for this step.
    Borrow,
    BorrowMut,
    /// The borrowed pointer, for somebody who may want one of his own.
    Lend,
    /// One more pointer to the same object.
    Point,
    /// A copy of a value that never changes.
    Copy,
    /// The slot is not used any more.
    Move,
    /// What is behind the last pointer. The program stops where it is not the last.
    TakeOut,
}

/// What `homes` finds for the steps of a function.
#[derive(Clone, Debug, Default)]
pub struct Homes {
    /// By the number of the slot.
    pub kinds: Vec<Kind>,
    /// The slots of things that are only lent, and still know of the names for their parts.
    pub guests: Vec<bool>,
    /// The slots for what stands right in an enum, which never changes.
    pub in_enums: Vec<bool>,
    /// By the number of the line, each slot that its step uses, in the order of the step.
    pub held: Vec<Vec<(Slot, Held)>>,
    /// The things that stay open, so that names can be had for what is in them.
    pub opened: Vec<Opened>,
    /// For each loop, the unchanged sources and the items that only it may touch.
    pub quiet: Vec<(usize, Slot)>,
    /// For each write, the previous look that can share one exclusive borrow with it.
    pub edits: Vec<Option<usize>>,
}

/// Something behind a pointer that is borrowed once for some lines beside each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opened {
    pub slot: Slot,
    /// It is opened before the line with this number,
    pub first: usize,
    /// and closed behind this one, which is in the same block.
    pub last: usize,
    /// Whether a step there changes it.
    pub changes: bool,
}

impl Kind {
    /// How a thing of this kind goes to somebody who does this with it, or `None` where it cannot.
    /// `is_last` says that nothing uses the slot afterwards, on any way, and `is_fixed` that it never changes.
    pub fn held(self, wants: Use, is_last: bool, is_fixed: bool) -> Option<Held> {
        use Layer::{Data, Pointer};

        Some(match (wants, self) {
            (Use::Look, _) => Held::Borrow,
            (Use::Change, Kind::View(Data)) => return None,
            (Use::Change, _) => Held::BorrowMut,

            (_, Kind::Value | Kind::Own) if is_last => Held::Move,
            (_, Kind::Value) => Held::Copy,
            (_, Kind::View(_) | Kind::Change(_)) if is_fixed => Held::Copy,

            (Use::Keep | Use::Reuse, Kind::Shared) if is_last => Held::Move,
            (
                Use::Keep | Use::Reuse,
                Kind::Shared | Kind::View(Pointer) | Kind::Change(Pointer),
            ) => Held::Point,
            (Use::Take, Kind::Shared) => Held::TakeOut,
            _ => return None,
        })
    }

    /// How it goes to a name that has it in the way `into`, or `None` where that cannot be.
    pub fn named(self, into: Kind, is_last: bool) -> Option<Held> {
        use Layer::{Data, Pointer};

        Some(match (self, into) {
            (_, Kind::View(_)) => Held::Borrow,
            (Kind::Change(one), Kind::Change(other)) if is_last && one == other => Held::Move,
            (Kind::Change(_), Kind::Change(_)) => Held::BorrowMut,
            (Kind::Item, Kind::Item) if is_last => Held::Move,
            (Kind::Item, Kind::Item) => Held::Point,
            (Kind::Own | Kind::Shared | Kind::Value, _) if is_last => Held::Move,

            (Kind::Value | Kind::View(Data), Kind::Value) => Held::Copy,
            (Kind::Shared | Kind::View(Pointer) | Kind::Change(Pointer), Kind::Shared) => {
                Held::Point
            }
            _ => return None,
        })
    }
}
