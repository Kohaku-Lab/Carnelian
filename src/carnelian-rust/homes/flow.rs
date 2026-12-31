//! How it goes from step to step whose a value is, along every way through a function.

use std::collections::HashMap;

use crate::diagnostics::Diagnostic;
use crate::homes::calls::Summary;
use crate::homes::owners::{Owned, Owner};
use crate::homes::reach::Reach;
use crate::homes::Summaries;
use crate::program::Exit;
use crate::source::Span;
use crate::steps::{Body, Line, Make, Slot, Step, Way};

/// Whose the value of each slot may be at a line. There is none where nobody comes.
pub type State = Option<Vec<Owned>>;

/// One walk through a function.
pub struct Flow<'a> {
    pub body: &'a Body,
    pub reach: &'a Reach,
    pub summaries: &'a Summaries,
    pub state: State,
    /// For each slot that is a part of another one, or the same, that other one.
    pub parents: HashMap<Slot, Slot>,
    /// The slots that hold a number which the program writes.
    pub numbers: HashMap<Slot, i64>,
    /// Which names an iterator still borrows while its loop runs.
    pub sources: HashMap<Slot, Vec<Slot>>,
    pub walking: Vec<Slot>,
    /// The slots that the closures around this line have captured.
    pub captured: Vec<Slot>,
    /// What is known behind each loop or scope, before its next round, and in each `except`.
    behind: HashMap<usize, State>,
    again: HashMap<usize, State>,
    failed: HashMap<usize, State>,
    /// The blocks around this line and what runs on the way out of them.
    pub(super) around: Vec<(Way, &'a [Line])>,
    pub summary: Summary,
    pub found: Vec<Diagnostic>,
    pub span: Span,
}

impl<'a> Flow<'a> {
    /// A walk that begins with what the caller gives.
    pub fn new(body: &'a Body, reach: &'a Reach, summaries: &'a Summaries) -> Self {
        let owned = body.slots.iter().enumerate().map(|(slot, kept)| match kept.given {
            Some(_) if kept.ty.can_change() => Owned::by(&Owner::Param(slot), &kept.ty, reach),
            _ => Owned::default(),
        });

        let takes = body.slots.iter().take_while(|kept| kept.given.is_some());
        let names = takes.clone().map(|kept| kept.name.clone().unwrap_or_default()).collect();
        let takes = takes.map(|kept| kept.ty.bare().clone());

        Self {
            body,
            reach,
            summaries,
            state: Some(owned.collect()),
            parents: HashMap::new(),
            numbers: HashMap::new(),
            sources: HashMap::new(),
            walking: Vec::new(),
            captured: Vec::new(),

            behind: HashMap::new(),
            again: HashMap::new(),
            failed: HashMap::new(),
            around: Vec::new(),
            summary: Summary { names, takes: takes.collect(), ..Summary::default() },
            found: Vec::new(),
            span: Span::new(0, 0),
        }
    }

    /// Goes through the function: what it does with what it gets, and what it does not say.
    pub fn go(mut self) -> (Summary, Vec<Diagnostic>) {
        self.lines(&self.body.lines);
        let mut seen = std::collections::HashSet::new();
        self.found.retain(|one| seen.insert((one.span, one.message.clone())));
        (self.summary, self.found)
    }

    /// Line after line.
    fn lines(&mut self, lines: &'a [Line]) {
        for line in lines {
            self.span = line.span;
            if self.state.is_some() {
                self.check_reads(&line.step);
                self.step(&line.step);
            }
        }
    }

    /// One step.
    fn step(&mut self, step: &'a Step) {
        match step {
            Step::Make { into, what } => self.make(*into, what),
            Step::Name { into, place } => {
                let owned = self.at(place);
                self.gets(*into, owned);
                self.parents.insert(*into, place.root);
            }

            Step::Put { place, from } => {
                let owned = self.of(*from);
                if place.path.is_empty() {
                    self.check_walk(place.root);
                    self.gets(place.root, owned);
                } else {
                    self.changes_at(place);
                    self.takes_in(place.root, &owned);
                }
            }

            Step::Call { into, does, args } => self.call(*into, does, args),
            Step::Try { into, does, args, failed, .. } => {
                let before = self.state.clone();
                self.call(*into, does, args);
                let after = std::mem::replace(&mut self.state, before);
                self.lines(failed);
                join(&mut self.state, after);
            }

            Step::Choose { yes, no, .. } => {
                let before = self.state.clone();
                self.lines(yes);
                let after = std::mem::replace(&mut self.state, before);
                self.lines(no);
                join(&mut self.state, after);
            }

            Step::Open { on, parts, no, .. } => {
                let before = self.state.clone();
                self.lines(no);
                self.state = before;
                let part = self.of(*on).part();
                parts.iter().flatten().for_each(|slot| self.gets(*slot, part.clone()));
            }

            Step::Together(calls) => self.lines(calls),
            Step::Batch { .. } => self.batch(step),
            Step::Leave { to, with } => self.leaves(*to, *with),
            Step::Rust(_) => self.moves_all(),
            _ => self.nested(step),
        }
    }

    /// A step that others leave.
    fn nested(&mut self, step: &'a Step) {
        match step {
            Step::Loop { way, body } => {
                self.around.push((Way::Behind(*way), &[]));
                let outside = self.walking.len();

                // Once more until a round brings nothing new.
                loop {
                    let before = self.state.clone();
                    self.lines(body);
                    let mut next = self.state.take();
                    join(&mut next, self.again.remove(way).flatten());
                    join(&mut next, before.clone());

                    self.state = next;
                    if self.state == before {
                        break;
                    }
                }
                self.walking.truncate(outside);
                self.around.pop();
                self.state = self.behind.remove(way).flatten();
            }

            Step::Scope { way, body, closes } => {
                self.around.push((Way::Behind(*way), closes));
                self.lines(body);
                self.around.pop();
                join(&mut self.state, self.behind.remove(way).flatten());
                self.lines(closes);
            }
            Step::Catch { number, body, handlers } => {
                self.around.push((Way::Failed(Exit::Try(*number)), &[]));
                self.lines(body);
                self.around.pop();
                let mut after = self.state.take();

                let failed = self.failed.remove(number).flatten();
                for one in handlers {
                    self.state = failed.clone();
                    self.lines(&one.body);
                    join(&mut after, self.state.take());
                }
                self.state = after;
            }
            _ => {}
        }
    }

    /// The inputs and output of one independent item.
    fn batch(&mut self, step: &'a Step) {
        if let Step::Batch { input, params, work, into, .. } = step {
            let item = self.of(*input).part();
            params.iter().for_each(|&i| self.gets(i, item.clone()));
            self.gets(*into, Owned::default());
            self.lines(work);
        }
    }

    /// Something new, with others in it.
    fn make(&mut self, into: Slot, what: &'a Make) {
        if let Make::Int(number) = what {
            self.numbers.insert(into, *number);
        }

        let parts: Vec<Slot> = match what {
            Make::Const { of, name, .. } if self.body.slots[into].ty.can_change() => {
                let name = of.iter().map(String::as_str).chain([name.as_str()]);
                let owner = Owner::File(name.collect::<Vec<_>>().join("."));
                let owned = Owned::by(&owner, &self.body.slots[into].ty, self.reach);
                return self.gets(into, owned);
            }

            Make::Some(one) => {
                let owned = self.of(*one);
                return self.gets(into, owned);
            }
            Make::Tuple(all) | Make::List(all) | Make::Set(all) => all.clone(),
            Make::Object { fields: all, .. } | Make::Variant { parts: all, .. } => all.clone(),
            Make::Dict(entries) => entries.iter().flat_map(|(key, one)| [*key, *one]).collect(),

            // It may run whenever somebody calls it, with what is around it now.
            Make::Closure { captures, body, .. } => {
                let around = std::mem::take(&mut self.around);
                let state = self.state.clone();
                let before = self.captured.len();

                self.captured.extend(captures);
                self.lines(body);
                self.captured.truncate(before);
                self.state = state;
                self.around = around;
                Vec::new()
            }
            _ => Vec::new(),
        };

        let mut owned = Owned::default();
        parts.iter().for_each(|part| owned.joins(&self.of(*part).held()));
        self.gets(into, owned);
    }

    /// Every `finally` between this line and its destination.
    fn closes_before(&mut self, to: Way) {
        let target = if let Way::Again(way) = to { Way::Behind(way) } else { to };
        let from = self.around.iter().rposition(|(way, _)| *way == target).map_or(0, |at| at + 1);
        if self.around[from..].iter().all(|(_, closes)| closes.is_empty()) {
            return;
        }

        let around = self.around.clone();
        for at in (from..around.len()).rev() {
            self.around.truncate(at);
            self.lines(around[at].1);
        }
        self.around = around;
    }

    /// Goes on somewhere else.
    fn leaves(&mut self, to: Way, with: Option<Slot>) {
        if let (Way::Caller, Some(with)) = (to, with) {
            let owned = self.of(with);
            self.summary.gives.joins(&owned);
        }

        if !matches!(to, Way::Stop | Way::Never) {
            self.closes_before(to);
        }
        let state = self.state.take();
        let there = match to {
            Way::Behind(way) => self.behind.entry(way),
            Way::Again(way) => self.again.entry(way),
            Way::Failed(Exit::Try(number)) => self.failed.entry(number),
            _ => return,
        };
        join(there.or_default(), state);
    }
}

/// Lets a state be this or another one.
fn join(state: &mut State, other: State) {
    match (state.as_mut(), other) {
        (Some(state), Some(other)) => {
            state.iter_mut().zip(&other).for_each(|(one, other)| one.joins(other));
        }
        (None, other) => *state = other,
        _ => {}
    }
}
