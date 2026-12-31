//! Names that Python has. Python keeps them for longer than it needs them, so they give way: when their part moves,
//! they end, and whoever uses one after that is told what moved it.

use std::cell::RefCell;
use std::fmt::{Debug, Formatter, Result};
use std::sync::{Arc, Weak};

use crate::own::parts::names::{Name, Number, Step, Trail};

/// Something that holds a name, of any kind.
pub(in crate::own) trait Kept: Send + Sync {}

impl<T: Send + Sync> Kept for T {}

/// An object of Python that stands for a part, and ends when the thing goes away as a whole.
pub(in crate::own) trait Ends: Send + Sync {
    /// The thing, and the name of the part.
    fn stands(&self) -> Option<Spot>;

    /// Ends it, unless its part moved before. Then it goes on to say what did that.
    fn end(&self, what: &str);
}

/// A part of a thing: where the names of the thing are, and the number of its own.
pub(in crate::own) type Spot = (usize, Option<Number>);

/// What more there is to know of a name that Python has.
pub(super) struct Yielding {
    /// How many calls use it now. As long as one does, it keeps its part there.
    pub(super) pins: usize,
    /// What moved its part.
    pub(super) moved: Option<Box<str>>,
    /// Who holds the name.
    kept: Weak<dyn Kept>,
}

impl Debug for Yielding {
    fn fmt(&self, out: &mut Formatter<'_>) -> Result {
        out.debug_struct("Yielding").field("moved", &self.moved).finish_non_exhaustive()
    }
}

/// The objects of Python that stand for a part of one thing.
#[derive(Default)]
pub(super) struct Cells(RefCell<Vec<Weak<dyn Ends>>>);

impl Debug for Cells {
    fn fmt(&self, out: &mut Formatter<'_>) -> Result {
        out.debug_struct("Cells").finish_non_exhaustive()
    }
}

impl Trail<'_> {
    /// Gives a name to Python. Those before it are of Python already, or there are none.
    pub(in crate::own) fn gives_way(self, kept: Weak<dyn Kept>) {
        let (Some(names), Some(here)) = (self.names(), self.here) else { return };
        let mut all = names.all.borrow_mut();
        let is_first = |one: Number| all.names[one].python.is_some();
        assert!(all.names[here].uses == 1 && all.names[here].before.is_none_or(is_first));
        all.names[here].python = Some(Yielding { pins: 0, moved: None, kept });
    }

    /// Keeps all parts on the way in their places for a call, or lets go of them again.
    pub(in crate::own) fn pin(self, is_on: bool) {
        let Some(names) = self.names.filter(|_| self.is_here()) else { return };
        let mut all = names.all.borrow_mut();
        let mut next = self.here;

        while let Some(number) = next {
            if let Some(python) = &mut all.names[number].python {
                python.pins = if is_on { python.pins + 1 } else { python.pins - 1 };
            }
            next = all.names[number].before;
        }
    }

    /// Ends the names of Python that go on from here by a step for which `moves` holds, because of `what`.
    pub(in crate::own) fn end(self, moves: impl Fn(Step) -> bool, what: &str) {
        let Some(names) = self.names() else { return };
        let mut all = names.all.borrow_mut();
        for one in 0..all.names.len() {
            let name = &all.names[one];
            let is_there = name.uses > 0 && moves(name.step) && all.is_same(name.before, self.here);
            if let Some(python) = all.names[one].python.as_mut().filter(|_| is_there) {
                python.moved.get_or_insert_with(|| what.into());
            }
        }
    }

    /// What moved the part, or something that it stood in.
    #[inline]
    pub(in crate::own) fn moved(self) -> Option<String> {
        let all = self.names()?.all.borrow();
        let mut next = self.here;
        while let Some(number) = next {
            let name = &all.names[number];
            if let Some(what) = name.python.as_ref().and_then(|python| python.moved.as_ref()) {
                return Some(what.to_string());
            }
            next = name.before;
        }
        None
    }

    /// Which part of which thing this is.
    pub(in crate::own) fn spot(self) -> Spot {
        (self.names.map_or(0, |names| std::ptr::from_ref(names).addr()), self.here)
    }

    /// Whether both stand for the same part of the same thing.
    pub(in crate::own) fn is_at(self, other: Self) -> bool {
        let is_same = |names: &super::Names| names.all.borrow().is_same(self.here, other.here);
        self.spot().0 == other.spot().0 && self.names().is_some_and(is_same)
    }

    /// Notes an object of Python that stands for this part. The thing knows all of them, whoever found it.
    pub(in crate::own) fn note(self, cell: Weak<dyn Ends>) {
        let Some(names) = self.names() else { return };
        let mut cells = names.cells.0.borrow_mut();
        if cells.len() == cells.capacity() {
            cells.retain(|one| one.strong_count() > 0);
        }
        cells.push(cell);
    }

    /// The objects of Python whose end lets go of the thing, which `holders` hold beside its owner. There is no
    /// answer when anything else may hold it: each holder of each name has to be known.
    pub(in crate::own) fn only_python(self, holders: usize) -> Option<Vec<Arc<dyn Ends>>> {
        let names = self.names()?;
        let cells: Vec<_> = names.cells.0.borrow().iter().filter_map(Weak::upgrade).collect();
        let all = names.all.borrow();

        // Who holds each name: objects of Python, and the names that go on from it.
        let mut known = vec![0; all.names.len()];
        for (thing, number) in cells.iter().filter_map(|one| one.stands()) {
            if thing == self.spot().0 {
                known[number?] += 1;
            }
        }
        let mut first = 0;
        for name in all.names.iter().filter(|name| name.uses > 0) {
            match name.before {
                Some(before) => known[before] += 1,
                None => first += 1,
            }
        }

        // A name that nobody holds was let go on a thread that may not say so. It holds the thing for ever.
        let is_known = |(at, name): (usize, &Name)| {
            let python = name.python.as_ref().filter(|python| python.pins == 0);
            let holds = python.map_or(0, |python| python.kept.strong_count());
            name.uses == 0 || holds > 0 && holds == known[at]
        };
        let is_all = first == holders && all.names.iter().enumerate().all(is_known);
        is_all.then_some(cells)
    }
}
