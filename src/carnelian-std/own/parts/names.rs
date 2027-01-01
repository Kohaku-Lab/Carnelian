//! The names that stand for parts of a thing now, each with its way there.

use std::cell::RefCell;
use std::fmt::{Debug, Formatter, Result};

#[cfg(feature = "python")]
use crate::own::parts::yielding::{Cells, Yielding};

/// One step from a thing to a part of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Field(&'static str),
    Item(usize),
    /// The hash of a key. Two keys with the same one count as the same key.
    Key(u64),
}

/// The number of a name that is known.
pub type Number = usize;

/// A name: the last step of its way, and the name for everything before that.
#[derive(Debug)]
pub(super) struct Name {
    pub(super) step: Step,
    pub(super) before: Option<Number>,
    /// How many have it. With none, the place is free for another name.
    pub(super) uses: usize,
    next_free: Option<Number>,
    /// What more there is to know of a name that Python has.
    #[cfg(feature = "python")]
    pub(super) python: Option<Yielding>,
}

/// All names for the parts of one thing.
///
/// A name has the one before it as long as it is there itself. So each step of its way is a name, too.
#[derive(Debug, Default)]
pub struct Names {
    pub(super) all: RefCell<Known>,
    /// The objects of Python that stand for a part.
    #[cfg(feature = "python")]
    pub(super) cells: Cells,
}

/// The names, and the first place among them that is free.
#[derive(Debug, Default)]
pub(super) struct Known {
    pub(super) names: Vec<Name>,
    free: Option<Number>,
}

/// A thing or a part of it, as the way to it.
///
/// Somebody can keep it. So each look at the names asks again whether this thread may.
#[derive(Clone, Copy)]
pub struct Trail<'a> {
    /// Nothing is noted where nothing can move.
    pub(super) names: Option<&'a Names>,
    pub(super) here: Option<Number>,
    /// Whether Python has the thing, too.
    #[cfg(feature = "python")]
    is_shared: bool,
}

impl Debug for Trail<'_> {
    /// Shows the number alone, without a look at the names.
    fn fmt(&self, out: &mut Formatter<'_>) -> Result {
        out.debug_struct("Trail").field("here", &self.here).finish_non_exhaustive()
    }
}

impl<'a> Trail<'a> {
    /// The thing itself.
    #[inline]
    pub fn start(names: &'a Names) -> Self {
        Self {
            names: Some(names),
            here: None,
            #[cfg(feature = "python")]
            is_shared: false,
        }
    }

    /// Whether two names lead to the same part of the same registered object.
    pub fn is_at(self, other: Self) -> bool {
        let (Some(a), Some(b)) = (self.names(), other.names()) else { return false };
        std::ptr::eq(a, b) && a.all.borrow().is_same(self.here, other.here)
    }

    /// A thing that is only lent to be looked at. Nothing in it moves as long as that is so.
    #[inline]
    pub fn still() -> Self {
        Self {
            names: None,
            here: None,
            #[cfg(feature = "python")]
            is_shared: false,
        }
    }

    /// The same way in a thing that Python has, too.
    #[cfg(feature = "python")]
    #[inline]
    pub(in crate::own) fn shared(self) -> Self {
        Self { is_shared: true, ..self }
    }

    /// Whether this thread may look at the names.
    #[inline]
    pub(super) fn is_here(self) -> bool {
        #[cfg(feature = "python")]
        if self.is_shared {
            return crate::shared::python::is_attached();
        }
        true
    }

    /// The names, or a stop on a thread that may not look at them.
    #[inline]
    pub(super) fn names(self) -> Option<&'a Names> {
        #[cfg(feature = "python")]
        if self.is_shared {
            crate::shared::python::require();
        }
        self.names
    }

    /// The part with the name `number`.
    #[inline]
    pub(super) fn at(self, number: Number) -> Self {
        Self { here: Some(number), ..self }
    }

    /// Notes a name for what is one step further.
    #[inline]
    pub(super) fn name(self, step: Step) -> Number {
        let Some(names) = self.names() else { return 0 };
        let mut all = names.all.borrow_mut();
        let name = Name {
            step,
            before: self.here,
            uses: 1,
            next_free: None,
            #[cfg(feature = "python")]
            python: None,
        };

        match all.free {
            Some(number) => {
                all.free = all.names[number].next_free;
                all.names[number] = name;
                number
            }
            None => {
                all.names.push(name);
                all.names.len() - 1
            }
        }
    }

    /// Notes that one more has a name.
    #[inline]
    pub(super) fn again(self, number: Number) {
        if let Some(names) = self.names() {
            names.all.borrow_mut().names[number].uses += 1;
        }
    }

    /// Notes that one of those who have a name is done with it. Who may not look at the names leaves it
    /// there, and what it stands for never moves.
    #[inline]
    pub(super) fn done(self, number: Number) {
        let Some(names) = self.names.filter(|_| self.is_here()) else { return };
        let mut all = names.all.borrow_mut();
        all.names[number].uses -= 1;

        if all.names[number].uses == 0 {
            #[cfg(feature = "python")]
            all.names[number].python.take();
            all.names[number].next_free = all.free;
            all.free = Some(number);
        }
    }

    /// Whether a name that keeps its part there goes through here, and on by a step for which `moves` holds.
    #[inline]
    pub(in crate::own) fn has(self, moves: impl Fn(Step) -> bool) -> bool {
        let Some(names) = self.names() else { return false };
        let all = names.all.borrow();
        let mut there = all.names.iter().filter(|name| name.uses > 0);
        there.any(|name| {
            !name.gives_way() && moves(name.step) && all.is_same(name.before, self.here)
        })
    }
}

impl Name {
    /// Whether the part may move, which ends the name.
    #[inline]
    fn gives_way(&self) -> bool {
        #[cfg(feature = "python")]
        if let Some(python) = &self.python {
            return python.pins == 0;
        }
        false
    }

    /// Whether its part has moved. It stands for no place any more, even if something else is there now.
    #[inline]
    fn has_moved(&self) -> bool {
        #[cfg(feature = "python")]
        if let Some(python) = &self.python {
            return python.moved.is_some();
        }
        false
    }
}

impl Known {
    /// Whether two names stand for the same part, whoever noted them.
    #[inline]
    pub(super) fn is_same(&self, mut one: Option<Number>, mut other: Option<Number>) -> bool {
        while one != other {
            let (Some(first), Some(second)) = (one, other) else { return false };
            let (first, second) = (&self.names[first], &self.names[second]);
            if first.step != second.step || first.has_moved() || second.has_moved() {
                return false;
            }
            (one, other) = (first.before, second.before);
        }
        true
    }
}
