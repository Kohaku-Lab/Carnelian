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
    /// By the number of the line, for each slot that its step uses, in the order of the step.
    pub held: Vec<Vec<Held>>,
    /// By the number of the line, the borrows that nothing needs behind it.
    pub ends: Vec<Vec<Slot>>,
}

impl Kind {
    /// How a thing of this kind goes to somebody who does this with it, or `None` where it cannot.
    /// `is_last` says that nothing uses the slot afterwards, on any way.
    pub fn held(self, wants: Use, is_last: bool) -> Option<Held> {
        use Layer::{Data, Pointer};

        Some(match (wants, self) {
            (Use::Look, _) => Held::Borrow,
            (Use::Change, Kind::View(Data)) => return None,
            (Use::Change, _) => Held::BorrowMut,

            (_, Kind::Value | Kind::Shared | Kind::Own) if is_last && wants == Use::Keep => {
                Held::Move
            }
            (_, Kind::Value) => {
                if is_last {
                    Held::Move
                } else {
                    Held::Copy
                }
            }

            (Use::Keep, Kind::Shared | Kind::View(Pointer) | Kind::Change(Pointer)) => Held::Point,
            (Use::Take, Kind::Shared) => Held::TakeOut,
            (Use::Take, Kind::Own) if is_last => Held::Move,
            _ => return None,
        })
    }
}
