//! Which functions can run without Python's GIL, and which of them do.
//!
//! - `found`: what one function or one constant does itself
//! - `boundary`: what may go into such a call and come out of it
//! - `long`: what takes long enough for others to run meanwhile

mod boundary;
mod found;
mod long;

use std::collections::{HashMap, HashSet};

use crate::program::{Function, Program};
use crate::source::Span;
use found::{Found, Key};

pub use boundary::{containers, is_container};

/// What keeps a function with Python, and where it stands.
#[derive(Clone, Debug)]
pub struct Reason {
    pub what: String,
    pub span: Span,
}

impl Reason {
    /// Something that the function does at a place.
    fn new(what: impl Into<String>, span: Span) -> Self {
        Self { what: what.into(), span }
    }
}

/// The functions and constants of a file, with what each one uses.
pub struct Detaching {
    all: HashMap<Key, Found>,
}

impl Detaching {
    /// Looks at every function and every constant that is made when the program runs.
    pub fn new(program: &Program) -> Self {
        let functions =
            program.functions.iter().map(|one| (Key::Call(one.name.clone()), Found::function(one)));

        let of_file = program.consts.iter().map(|one| (None, one));
        let of_classes = program
            .classes
            .iter()
            .flat_map(|class| class.consts.iter().map(|one| (Some(class.name.path.clone()), one)));
        let of_enums = program
            .enums
            .iter()
            .flat_map(|class| class.consts.iter().map(|one| (Some(class.name.clone()), one)));

        let constants = of_file.chain(of_classes).chain(of_enums);
        let constants = constants.filter(|(_, one)| !one.value.is_static_value());
        let constants = constants
            .map(|(owner, one)| (Key::Read(owner, one.name.clone()), Found::constant(one)));

        Self { all: functions.chain(constants).collect() }
    }

    /// Why a function that Python calls has to keep the GIL, if it has to.
    pub fn kept(&self, one: &Function) -> Option<Reason> {
        if let Some(reason) = boundary::refused(one) {
            return Some(reason);
        }

        for (key, from) in self.uses(&one.name) {
            let Some(found) = self.all.get(&key) else {
                let what = format!("uses `{}` of another file", key.name());
                return Some(Reason::new(what, from));
            };
            if let Some(reason) = &found.reason {
                return Some(reason.clone());
            }

            // Everybody has the same constant, so it is made with the pointers of Python.
            if matches!(key, Key::Read(..)) && self.has_pointers(&key) {
                let what = format!("reads `{}`, which is made with shared containers", key.name());
                return Some(Reason::new(what, from));
            }
        }
        None
    }

    /// Whether a function takes long, by itself or by what it calls.
    pub fn is_long(&self, name: &str) -> bool {
        let is_long = |key: &Key| self.all.get(key).is_some_and(|found| found.is_long);
        self.uses(name).iter().any(|(key, _)| matches!(key, Key::Call(_)) && is_long(key))
    }

    /// The functions that need pointers of their own when this one runs without the GIL.
    ///
    /// The others are the same with and without it.
    pub fn copied(&self, name: &str) -> HashSet<String> {
        let calls = self.uses(name).into_iter().filter_map(|(key, _)| match &key {
            Key::Call(name) if self.has_pointers(&key) || self.fails(&key) => Some(name.clone()),
            _ => None,
        });
        calls.collect()
    }

    /// Whether something meets a container, by itself or by what it uses.
    fn has_pointers(&self, key: &Key) -> bool {
        let mut has_some = false;
        self.walk(key, &mut |key, _| {
            has_some |= self.all.get(key).is_some_and(|found| found.has_pointers);
        });
        has_some
    }

    /// Whether a function may raise something. The type of the error belongs to where it runs.
    fn fails(&self, key: &Key) -> bool {
        self.all.get(key).is_some_and(|found| found.fails)
    }

    /// A function with everything that it uses, each with the place that leads there.
    fn uses(&self, name: &str) -> Vec<(Key, Span)> {
        let mut all = Vec::new();
        self.walk(&Key::Call(name.to_owned()), &mut |key, from| all.push((key.clone(), from)));
        all
    }

    /// Goes to something and to all that it uses, once to each.
    fn walk(&self, start: &Key, visit: &mut dyn FnMut(&Key, Span)) {
        let mut seen = HashSet::new();
        let mut pending = vec![(start.clone(), Span::default())];

        while let Some((key, from)) = pending.pop() {
            if !seen.insert(key.clone()) {
                continue;
            }
            visit(&key, from);
            if let Some(found) = self.all.get(&key) {
                pending.extend(found.uses.iter().rev().cloned());
            }
        }
    }
}
