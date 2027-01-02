//! Which local functions can still read a name when that binding gets another value.
mod calls;
pub(super) use calls::retained;
use std::collections::{BTreeSet, VecDeque};

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::{name_of, Graph, Reach, Summaries};
use crate::program::{Captured, Exit, Function, Program};
use crate::source::{SourceFile, Span};
use crate::steps::{Body, Does, Line, Make, Slot, Step, Way};
use crate::types::builtins::Method;
use crate::types::Type;

/// Keep only the extra call-time inputs needed on a reachable path. A stored callback cannot take one.
pub(super) fn check(
    program: &mut Program,
    bodies: &[(String, Body)],
    known: (&Summaries, &Reach),
    file: &SourceFile,
    wrong: &mut Vec<Diagnostic>,
) -> bool {
    let names: Vec<_> =
        program.all_functions().map(|(one, class)| name_of(&one.name, class)).collect();
    let active = program.functions_mut().zip(names).filter(|(one, _)| !one.captures.is_empty());
    let mut lifted = false;
    for (one, name) in active {
        if let Some((_, body)) = bodies.iter().find(|(key, _)| key == &name) {
            lifted |= check_body(one, body, known, file, wrong);
        }
    }
    lifted
}

/// Which of one function's closures can read a binding after a write.
fn check_body(
    function: &mut Function,
    body: &Body,
    (summaries, reach): (&Summaries, &Reach),
    file: &SourceFile,
    wrong: &mut Vec<Diagnostic>,
) -> bool {
    let graph = Graph::bindings(body);
    let mut lifted = false;
    for line in &graph.lines {
        let Step::Make { into, what: Make::Closure { .. } } = &line.step else { continue };
        for capture in function.captures.iter().filter(|one| one.at == line.span) {
            let binding = Binding { body, graph: &graph, capture, summaries, reach };
            let mut kept = false;
            let write = binding.replaced(line.number, *into, &mut kept);

            if let (true, Some(factory)) = (kept, &capture.factory) {
                let name = &function.vars[capture.var].name;
                wrong.push(crate::check::capture_error(name, capture.at, factory.clone()));
                continue;
            }

            let Some(write) = write else { continue };
            if let Some(local) = capture.direct.filter(|_| !kept) {
                let inputs = function.late.entry(local).or_default();
                if !inputs.contains(&capture.var) {
                    inputs.push(capture.var);
                    lifted = true;
                }
            } else {
                wrong.push(binding.error(file, *into, write));
            }
        }
    }

    lifted
}

/// One captured name, and the possible paths through its defining scope.
struct Binding<'a> {
    body: &'a Body,
    graph: &'a Graph<'a>,
    capture: &'a Captured,
    summaries: &'a Summaries,
    reach: &'a Reach,
}

/// A local alias can die or be replaced. A function handed to somebody else may stay with them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Held {
    Here(Slot),
    Away,
}

impl Binding<'_> {
    /// An escaping function can outlive each enclosing call that also captured this binding.
    fn replaced(&self, mut made: usize, mut into: Slot, kept: &mut bool) -> Option<Span> {
        let mut enclosing = false;
        loop {
            let mut escapes = false;
            let write = self.follow(made, into, enclosing, &mut escapes);
            *kept |= escapes;
            if write.is_some() {
                return write;
            }
            if !escapes {
                return None;
            }

            let parent = self.graph.lines.iter().rev().find_map(|line| {
                let Step::Make { into, what: Make::Closure { body, captures, .. } } = &line.step
                else {
                    return None;
                };
                (captures.contains(&self.capture.var) && inside(body, made))
                    .then_some((line.number, *into))
            });
            (made, into) = parent?;
            enclosing = true;
        }
    }

    /// In the enclosing scope, the inner function can only exist once its maker has run or escaped.
    fn follow(&self, made: usize, into: Slot, enclosing: bool, escapes: &mut bool) -> Option<Span> {
        let mut visited = BTreeSet::new();
        let first = self.graph.next[made].iter().map(|&at| (at, Held::Here(into), None, None));
        let mut work = VecDeque::from_iter(first);

        while let Some((at, held, mut write, mut leaving)) = work.pop_front() {
            if !visited.insert((at, held, write.is_some(), leaving)) {
                continue;
            }
            let line = self.graph.lines[at];
            // Already stale copies may be used after a fresh binding.
            if write.is_none() && self.fresh(line) {
                continue;
            }
            if (!enclosing || held == Held::Away) && self.reassigns(line) {
                write.get_or_insert(line.span);
            }

            let step = &line.step;
            if let Step::Leave { to: Way::Caller | Way::Failed(Exit::Caller), .. } = step {
                leaving = Some(at);
            }
            let mut follow = |one| {
                for &next in &self.graph.next[at] {
                    if leaving.is_none_or(|from| self.on_exit(from, next)) {
                        work.push_back((next, one, write, leaving));
                    }
                }
            };

            match held {
                Held::Away if write.is_some() => return write,
                Held::Away => follow(held),
                Held::Here(slot) => {
                    if let Some(copy) = self.copies(step, slot, enclosing) {
                        *escapes |= copy == Held::Away;
                        follow(copy);
                    }

                    if reads(step, slot) && write.is_some() {
                        return write;
                    }
                    if !overwrites(step, slot) {
                        follow(held);
                    }
                }
            }
        }
        None
    }

    /// `finally` can also run for a path that continues after the `try`. A return cannot follow it.
    fn on_exit(&self, from: usize, next: usize) -> bool {
        self.graph.lines.iter().any(|line| {
            let Step::Scope { body, closes, .. } = &line.step else { return false };
            inside(body, from) && inside(closes, next)
        })
    }

    /// The next turn starts a fresh binding for declarations in this loop, including its test.
    fn fresh(&self, line: &Line) -> bool {
        match line.step {
            Step::Name { into, .. } => into == self.capture.var,
            Step::Loop { .. } => {
                let site = self.body.slots[self.capture.var].site;
                let within = line.span.start..line.span.end;
                within.contains(&site) && within.contains(&self.capture.at.start)
            }
            _ => false,
        }
    }

    /// Changing part of a shared object does not change the binding that leads to it.
    fn reassigns(&self, line: &Line) -> bool {
        let var = self.capture.var;
        match &line.step {
            Step::Put { place, .. } => place.path.is_empty() && place.root == var,
            Step::Name { into, .. } => self.body.slots[*into].name == self.body.slots[var].name,
            _ => false,
        }
    }

    /// Show both the creation and the conflicting assignment, and how to keep a separate value.
    fn error(&self, file: &SourceFile, into: Slot, write: Span) -> Diagnostic {
        let binding = &self.body.slots[self.capture.var];
        let name = binding.name.as_deref().unwrap_or("value");
        let line = file.place(write.start).line;
        let message = format!("a stored function needs a value that stays the same, but looks at `{name}`, assigned again on line {line}");
        let wrong = Diagnostic::new(Kind::Type, self.capture.at, message);
        let write = format!("saved_{name} = {name}");
        let wrong = wrong.or(format!("use `saved_{name}` inside the function instead"), write);

        let Type::Function(sig) = &self.body.slots[into].ty else { return wrong };
        let args = sig.takes.iter().map(|one| one.ty.to_string()).collect::<Vec<_>>().join(", ");
        let result = match &sig.gives {
            Type::None => String::new(),
            ty => format!(" -> {ty}"),
        };
        let write = format!("def make({name}: {}) -> ({args}){result}:", binding.ty);
        wrong.or("give a function the value, and return this one", write)
    }

    /// Where the same function may still be found after a step. A direct invocation does not keep it.
    fn copies(&self, step: &Step, slot: Slot, enclosing: bool) -> Option<Held> {
        match step {
            Step::Make { into, what: Make::List(items) } if items.contains(&slot) => {
                Some(Held::Here(*into))
            }
            Step::Call { does: Does::Part(Method::Append), args, .. }
                if args.get(1) == Some(&slot) && self.local_list(args[0]) =>
            {
                Some(Held::Here(args[0]))
            }

            Step::Name { into, place } if place.root == slot => Some(Held::Here(*into)),
            Step::Put { place, from } if *from == slot && place.path.is_empty() => {
                Some(Held::Here(place.root))
            }

            Step::Call { does, args, into } | Step::Try { does, args, into, .. }
                if args.contains(&slot) =>
            {
                (enclosing || self.kept(does, args, *into, slot)).then_some(Held::Away)
            }
            _ if reads(step, slot) => Some(Held::Away),
            _ => None,
        }
    }

    /// A fresh list with no previous aliases cannot carry a callback past its last local use.
    fn local_list(&self, slot: Slot) -> bool {
        let mut source = None;
        for line in &self.graph.lines {
            match &line.step {
                Step::Name { into, place } if *into == slot && place.path.is_empty() => {
                    if source.replace(place.root).is_some() {
                        return false;
                    }
                }

                Step::Name { place, .. } if place.root == slot && !place.path.is_empty() => {}
                Step::Call { does: Does::Part(Method::Append), args, .. }
                    if args.first() == Some(&slot) => {}
                step if reads(step, slot) || overwrites(step, slot) => return false,
                _ => {}
            }
        }

        self.graph.lines.iter().any(|line| {
            matches!(&line.step, Step::Make { into, what: Make::List(_) } if Some(*into) == source)
        })
    }
}

/// Whether a line belongs to a block, including nested control flow.
fn inside(lines: &[Line], at: usize) -> bool {
    lines
        .iter()
        .any(|one| one.number == at || one.step.below().iter().any(|block| inside(block, at)))
}

/// Whether the step gives the alias another value.
fn overwrites(step: &Step, slot: Slot) -> bool {
    match step {
        Step::Name { into, .. } | Step::Make { into, .. } => *into == slot,
        Step::Put { place, .. } => place.root == slot && place.path.is_empty(),
        _ => false,
    }
}

/// Whether this step uses the value in the slot, as opposed to establishing a new one.
fn reads(step: &Step, slot: Slot) -> bool {
    match step {
        Step::Put { from, .. } => *from == slot,
        Step::Make { what, .. } => what.parts().contains(&slot),
        Step::Name { place, .. } => place.root == slot,
        Step::Call { args, .. } | Step::Try { args, .. } => args.contains(&slot),
        Step::Leave { with, .. } => *with == Some(slot),
        Step::Suspend(one) => *one == slot,
        _ => false,
    }
}
