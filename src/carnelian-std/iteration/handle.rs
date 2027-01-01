//! Handles to one shared position in a producer.

use std::cell::{Cell, RefCell};
use std::convert::Infallible;
use std::fmt::{Debug, Display};
use std::future::Future;
use std::io::Write;
use std::rc::Rc;

use super::pause::{machine, Output};
use crate::errors::said;

/// A request for an item, an explicit close or the release of the last handle.
#[derive(Clone, Copy, PartialEq)]
enum Request {
    Next,
    Close,
    Release,
}

/// One step, erased at the boundary of a producing function.
type Resume<T, E> = Box<dyn FnMut(Request) -> Result<Option<T>, E>>;

/// The shared state. The producer itself leaves the cell while it runs.
struct State<T, E> {
    resume: RefCell<Option<Resume<T, E>>>,
    running: Cell<bool>,
    site: Cell<&'static str>,
    report: fn(&str, E),
}

impl<T, E> State<T, E> {
    /// Advances once, or runs the rest of the cleanup. Errors are delivered only once.
    fn step(&self, request: Request) -> Result<Option<T>, E> {
        assert!(!self.running.get(), "this iterator is already running");
        let Some(mut resume) = self.resume.take() else { return Ok(None) };
        self.running.set(true);
        let result = resume(request);
        if matches!(result, Ok(Some(_))) {
            self.resume.replace(Some(resume));
        }
        self.running.set(false);
        result
    }
}

impl<T, E> Drop for State<T, E> {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            if let Err(error) = self.step(Request::Release) {
                (self.report)(self.site.get(), error);
            }
        }
    }
}

/// A handle to the remaining items. Clones advance the same iterator.
pub struct Iter<T, E, const FAILS: bool = true>(Rc<State<T, E>>);

/// An iterator whose items and cleanup never fail.
pub type PlainIter<T> = Iter<T, Infallible, false>;

impl<T, E, const FAILS: bool> std::fmt::Debug for Iter<T, E, FAILS> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<iterator>")
    }
}

impl<T, E, const FAILS: bool> PartialEq for Iter<T, E, FAILS> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<T, E, const FAILS: bool> Eq for Iter<T, E, FAILS> {}

impl<T, E, const FAILS: bool> Clone for Iter<T, E, FAILS> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T, E, const FAILS: bool> Iter<T, E, FAILS> {
    /// Creates the state machine without executing its body.
    pub fn new<F>(site: &'static str, start: impl FnOnce(Output<T>) -> F + 'static) -> Self
    where
        T: 'static,
        E: Display + Debug + 'static,
        F: Future<Output = Result<(), E>> + 'static,
    {
        let mut run = machine(start, false);
        Self::from_resume(site, Box::new(move |request| run(request != Request::Next)))
    }

    /// A generator whose outer source is already held. Its first poll checks `Output::closing`.
    pub fn prepared<F>(site: &'static str, start: impl FnOnce(Output<T>) -> F + 'static) -> Self
    where
        T: 'static,
        E: Display + Debug + 'static,
        F: Future<Output = Result<(), E>> + 'static,
    {
        let mut run = machine(start, true);
        Self::from_resume(site, Box::new(move |request| run(request != Request::Next)))
    }

    /// One shared state and its error reporter.
    fn from_resume(site: &'static str, resume: Resume<T, E>) -> Self
    where
        E: Display + Debug,
    {
        Self(Rc::new(State {
            resume: RefCell::new(Some(resume)),
            running: Cell::new(false),
            site: Cell::new(site),
            report: |at, error| {
                let _ = writeln!(std::io::stderr(), "{at}: closing an iterator: {}", said(&error));
            },
        }))
    }

    /// Changes only the error representation, not the position or the producer.
    pub fn map_error<D>(self, convert: impl Fn(E) -> D + 'static) -> Iter<T, D>
    where
        T: 'static,
        E: 'static,
        D: Display + Debug + 'static,
    {
        let site = self.0.site.get();
        Iter::from_resume(
            site,
            Box::new(move |request| {
                if request == Request::Release && Rc::strong_count(&self.0) != 1 {
                    return Ok(None);
                }
                self.0.step(request).map_err(&convert)
            }),
        )
    }

    /// Gives the next item or a single error, and nothing on exhaustion.
    pub fn try_next(&self) -> Result<Option<T>, E> {
        self.0.step(Request::Next)
    }

    /// Reads one item and gives an error on the last active release to the same caller.
    pub fn advance(self, site: &'static str) -> Result<Option<T>, E> {
        self.at(site);
        let item = self.try_next()?;
        self.release()?;
        Ok(item)
    }

    /// The next item, where reaching the end is a mistake.
    pub fn required(self, site: &'static str) -> Result<T, E> {
        let item = self.advance(site)?;
        Ok(item.unwrap_or_else(|| panic!("{site}: the iterator is exhausted; use next(g, None)")))
    }

    /// The next item or an eager default on exhaustion.
    pub fn or_default(self, site: &'static str, default: T) -> Result<T, E> {
        Ok(self.advance(site)?.unwrap_or(default))
    }

    /// Finishes the producer for all its handles.
    pub fn close(&self) -> Result<(), E> {
        self.0.step(Request::Close).map(|_| ())
    }

    /// Ends a walk that may have the last handle.
    pub fn release(self) -> Result<(), E> {
        if Rc::strong_count(&self.0) == 1 {
            self.0.step(Request::Release)?;
        }
        Ok(())
    }

    /// Releases a displaced handle after the replacement is visible.
    pub fn discard(self, site: &'static str) {
        if Rc::strong_count(&self.0) == 1 {
            self.at(site);
        }
    }

    /// Records where passive release would report a cleanup error.
    fn at(&self, site: &'static str) {
        self.0.site.set(site);
    }
}

impl<T, E> Iterator for Iter<T, E> {
    type Item = Result<T, E>;

    fn next(&mut self) -> Option<Self::Item> {
        self.try_next().transpose()
    }
}

impl<T> Iterator for PlainIter<T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        self.try_next().unwrap_or_else(|never| match never {})
    }
}
