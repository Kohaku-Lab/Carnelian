//! Names that get another variable, while a function above still looks at the one before.
//!
//! In Python both are one name, so that such a function would see the new value at its next call. The same goes for a
//! function of the file, once a function has something with its name.

use std::collections::BTreeSet;
use std::ops::Range;

use crate::check::checker::Checker;
use crate::check::flow::mentions;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, ExprKind, Role, Stmt, StmtKind, VarId, Variable};
use crate::source::Span;
use crate::syntax::tree::Name;

/// A name that means something else from a place on.
pub struct Hiding {
    /// The variable that it meant before, or nothing for a function of the file.
    pub var: Option<VarId>,
    name: Name,
    /// Where the line with it begins.
    start: usize,
    /// Where the lines begin that see the new one.
    pub from: usize,
    /// How another name is written there.
    write: String,
}

/// The functions with a name in these lines, and where each variable is said.
#[derive(Default)]
struct Said<'a> {
    functions: Vec<(VarId, usize, &'a [Expr])>,
    /// Where the lines of each of them are.
    bodies: Vec<Span>,
    vars: Vec<(VarId, usize)>,
    /// The calls of functions of the module, which those that call themselves have become.
    calls: Vec<(&'a str, usize)>,
    loops: Vec<Span>,
}

impl Checker {
    /// Notes that a name is about to get another variable on the line at `start`, for what comes `from` there on.
    pub fn hides(&mut self, name: &Name, (start, from): (usize, usize), write: &str) {
        let var = self.names.get(&name.text).and_then(|one| one.place.root());
        // A function in another one has names of its own.
        let is_own = |var: VarId| self.sealed.is_none_or(|first| var >= first);
        if var.map_or_else(|| self.heads.contains_key(&self.full(&name.text)), is_own) {
            let write = write.replace("NAME", &name.text);
            self.hidden.push(Hiding { var, name: name.clone(), start, from, write });
        }
    }

    /// Whether the name of a variable means another one from one of these places on.
    pub fn gets_another(&self, var: VarId, places: Range<usize>) -> bool {
        let known = &self.vars[var];
        let is_named = |other: &Variable| {
            let is_local = !matches!(other.role, Role::Item | Role::Waiting);
            is_local && other.name == known.name && places.contains(&other.site)
        };

        known.role != Role::Waiting && self.vars.iter().any(is_named)
            || self.hidden.iter().any(|one| one.var == Some(var) && places.contains(&one.from))
    }

    /// Checks that no function which looks at the earlier variable of a name runs behind the later one.
    pub fn check_hidden(&mut self, body: &[Stmt]) {
        if self.hidden.is_empty() {
            return;
        }

        let mut said = Said::default();
        said.lines(body);

        let helped = self.local_bodies().flat_map(mentions);
        let helped: Vec<_> = helped.map(|one| (self.full(&one.name), one.at)).collect();
        said.calls.extend(helped.iter().map(|(name, at)| (name.as_str(), *at)));

        let mut names = BTreeSet::new();
        for one in &self.hidden {
            let Some(message) = self.said_of(one, &said) else { continue };
            // Lines that are read twice note it twice.
            if names.insert(one.name.span.start) {
                let wrong = Diagnostic::new(Kind::Type, one.name.span, message);
                self.found.push(wrong.or("use another name", one.write.clone()));
            }
        }
    }

    /// What is wrong with giving a name something else, if anything is.
    fn said_of(&self, hiding: &Hiding, said: &Said) -> Option<String> {
        let name = &hiding.name.text;
        if let Some(var) = hiding.var {
            let reader = &self.vars[self.late_reader(hiding, var, said)?].name;
            return Some(format!(
                "`{reader}` looks at the `{name}` from before, and Python would show it the new one"
            ));
        }

        let is_called = said.is_called_above(&self.full(name), hiding);
        is_called.then(|| {
            let when = format!("`{name}` is called before it gets this value");
            format!("{when}, and Python looks for this one there, too")
        })
    }

    /// A function that looks at what the name meant before and may run later.
    fn late_reader(&self, hiding: &Hiding, var: VarId, said: &Said) -> Option<VarId> {
        let comes_again = |at: usize| {
            let mut around =
                said.loops.iter().filter(|one| one.start < hiding.start && hiding.start < one.end);
            around.any(|one| (one.start..hiding.from).contains(&at))
        };

        let is_later = |at: usize| at >= hiding.from || comes_again(at);

        // One that calls such a function looks at it, too.
        let mut looked = BTreeSet::from([var]);
        let mut readers = Vec::new();

        loop {
            let is_reader = |(var, at, looks): &&(VarId, usize, &[Expr])| {
                let is_above = *at < hiding.from || comes_again(*at);
                let sees = looks.iter().filter_map(Expr::root).any(|one| looked.contains(&one));
                is_above && sees && !self.vars[*var].stored && !readers.contains(var)
            };
            let Some((var, ..)) = said.functions.iter().find(is_reader) else { break };
            looked.insert(*var);
            readers.push(*var);
        }

        readers.into_iter().find(|reader| {
            let helper = self.local_helper(*reader);
            let is_said = said.vars.iter().any(|(var, at)| var == reader && is_later(*at));
            is_said || said.calls.iter().any(|(name, at)| Some(*name) == helper && is_later(*at))
        })
    }
}

impl<'a> Said<'a> {
    /// Whether the function around a name calls one of the file that is called the same, before the name gets
    /// something.
    fn is_called_above(&self, called: &str, hiding: &Hiding) -> bool {
        let line = hiding.start;
        let around = self.bodies.iter().filter(|one| one.start < line && line < one.end);
        let begin = around.map(|one| one.start).max().unwrap_or(0);
        let is_above = |at: &usize| (begin..hiding.from).contains(at);
        self.calls.iter().any(|(one, at)| *one == called && is_above(at))
    }

    /// Goes through these lines, with those of the functions in them.
    fn lines(&mut self, lines: &'a [Stmt]) {
        for line in lines {
            if matches!(line.kind, StmtKind::For { .. } | StmtKind::While { .. }) {
                self.loops.push(line.span);
            }

            if let StmtKind::Set { var, value, .. } = &line.kind {
                if let ExprKind::Closure(one) = &value.kind {
                    self.functions.push((*var, value.span.start, &one.looks));
                    let end = one.body.last().map_or(value.span.end, |line| line.span.end);
                    self.bodies.push(Span::new(value.span.start, end));

                    self.lines(&one.body);
                    one.value.iter().for_each(|value| self.value(value));
                    continue;
                }
            }

            line.values().into_iter().for_each(|value| self.value(value));
            line.blocks().into_iter().for_each(|block| self.lines(block));
        }
    }

    /// The same for a value.
    fn value(&mut self, value: &'a Expr) {
        match &value.kind {
            ExprKind::Local(var) => self.vars.push((*var, value.span.start)),
            ExprKind::Call { function, .. } => self.calls.push((function, value.span.start)),
            ExprKind::Closure(one) => {
                self.lines(&one.body);
                one.value.iter().for_each(|value| self.value(value));
            }
            _ => {}
        }
        value.children().into_iter().for_each(|one| self.value(one));
    }
}
