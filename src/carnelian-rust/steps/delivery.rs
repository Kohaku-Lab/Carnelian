//! The boundary between a worker result and its first use on the receiving thread.

use std::collections::BTreeMap;

use crate::program::{Function, Packed, RustName};
use crate::steps::{Body, Does, Kept, Line, Make, Slot, Step, Way};
use crate::types::Type;

/// A call selected by the worker plan, with its original result slot.
fn payload(function: &Function, line: &Line) -> Option<(Slot, Type)> {
    let (does, into) = match &line.step {
        Step::Call { does, into: Some(into), .. } | Step::Try { does, into: Some(into), .. } => {
            (does, *into)
        }
        _ => return None,
    };

    let Does::Function { name, .. } = does else { return None };
    let call = function.worker_calls.iter().find(|c| c.site == line.span && *name == c.entry)?;
    Some((into, call.payload.clone()?))
}

/// The result of the last call inside a callback or a row, without a local handle around it.
fn returned(function: &Function, slots: &mut [Kept], work: &mut Vec<Line>) -> Option<Type> {
    let mut last = work.pop()?;
    let item = match &mut last.step {
        Step::Leave { with: Some(slot), to: Way::Caller } => slot,
        Step::Call { args, .. } if args.len() == 2 => &mut args[1],
        _ => {
            work.push(last);
            return None;
        }
    };

    if let Some(data) = function.inline_parts.get(item) {
        work.push(last);
        return Some(Type::Own(Box::new(data.ty.clone())));
    }

    let mut ty = None;
    for line in work.iter().rev() {
        if let Some((slot, data)) = payload(function, line) {
            *item = slot;
            slots[slot].ty = data.clone();
            slots[slot].is_own = true;
            ty = Some(Type::Own(Box::new(data)));
            break;
        }
    }

    if ty.is_some()
        && matches!(work.last().map(|l| &l.step), Some(Step::Call { does: Does::Holds, args, .. }) if args == &[*item])
    {
        work.pop();
    }
    work.push(last);
    ty
}

/// Handle publication follows the whole group, including its last call on the main thread.
fn group(function: &Function, slots: &mut Vec<Kept>, jobs: &mut [Line], after: &mut Vec<Line>) {
    for line in jobs {
        let Some((into, data)) = payload(function, line) else { continue };
        if slots[into].is_own {
            continue;
        }
        publish(slots, line, after, into, data);
    }
}

/// An owned success slot, with the local handle made only on the receiving side.
fn publish(slots: &mut Vec<Kept>, line: &mut Line, after: &mut Vec<Line>, into: Slot, data: Type) {
    let mut raw = slots[into].clone();
    raw.name = None;
    raw.ty = data;
    raw.is_own = true;
    let next = slots.len();
    slots.push(raw);

    if let Step::Call { into, .. } | Step::Try { into, .. } = &mut line.step {
        *into = Some(next);
    }
    let step = Step::Call { into: Some(into), does: Does::Holds, args: vec![next] };
    after.push(Line { step, span: line.span, number: 0 });
}

/// The payload travels with the handle of the worker that produced it.
#[derive(Default)]
struct Threads {
    callbacks: BTreeMap<Slot, Type>,
    handles: BTreeMap<Slot, Type>,
}

impl Threads {
    /// A direct spawn, an assignment of the handle or a wait for that same thread.
    fn follow(&mut self, slots: &mut Vec<Kept>, line: &mut Line, after: &mut Vec<Line>) {
        let (into, data) = match &line.step {
            Step::Name { into, place } if place.path.is_empty() => {
                (*into, self.handles.get(&place.root))
            }
            Step::Put { place, from } if place.path.is_empty() => {
                (place.root, self.handles.get(from))
            }
            Step::Call { into: Some(into), does: Does::HandsOver, args } => {
                (*into, self.handles.get(&args[0]))
            }

            Step::Call { into: Some(into), does: Does::Crate(call), args } if matches!(&call.name, RustName::Path(path) if path == "std::thread::spawn") => {
                (*into, self.callbacks.get(&args[0]))
            }

            Step::Try { into: Some(into), does: Does::Crate(call), args, .. } if matches!(&call.name, RustName::Method(name) if name == "join") =>
            {
                if let Some(data) = self.handles.get(&args[0]) {
                    publish(slots, line, after, *into, data.clone());
                }
                return;
            }
            _ => return,
        };

        if let Some(data) = data.cloned() {
            if let Type::Rust(handle) = &mut slots[into].ty {
                if let [item] = &mut handle.args[..] {
                    *item = Type::Own(Box::new(data.clone()));
                }
            }
            self.handles.insert(into, data);
        } else {
            self.handles.remove(&into);
        }
    }
}

/// Apply each selected convention at the step where its result crosses the boundary.
fn deliver(
    function: &Function,
    slots: &mut Vec<Kept>,
    lines: &mut Vec<Line>,
    threads: &mut Threads,
) {
    let mut at = 0;
    while at < lines.len() {
        let line = &mut lines[at];
        let mut after = Vec::new();
        for block in line.step.below_mut() {
            deliver(function, slots, block, threads);
        }

        match &mut line.step {
            Step::Together(jobs) => group(function, slots, jobs, &mut after),
            Step::Make { what: Make::Closure { once: true, body, gives, .. }, into } => {
                if let Some(data) = returned(function, slots, body) {
                    if let Type::Function(sig) = &mut slots[*into].ty {
                        sig.gives = data.clone();
                    }

                    if let Type::Own(inner) = &data {
                        threads.callbacks.insert(*into, *inner.clone());
                    }
                    *gives = data;
                }
            }

            Step::Batch { waits: false, work, into, .. } => {
                if let Some(data) = returned(function, slots, work) {
                    let mut raw = slots[*into].clone();
                    raw.ty = Type::List(Box::new(data));
                    raw.is_own = true;
                    raw.name = None;
                    let next = slots.len();
                    slots.push(raw);

                    let step =
                        Step::Call { into: Some(*into), does: Does::Holds, args: vec![next] };
                    after.push(Line { step, span: line.span, number: 0 });
                    *into = next;
                    if let Some(Line { step: Step::Call { args, .. }, .. }) = work.last_mut() {
                        args[0] = next;
                    }
                }
            }
            _ => threads.follow(slots, line, &mut after),
        }

        at += 1;
        let count = after.len();
        lines.splice(at..at, after);
        at += count;
    }
}

/// An ordinary record with local fields travels as the fields themselves.
fn fields(parts: &BTreeMap<Slot, Packed>, lines: &mut [Line]) {
    for line in lines {
        if let Step::Call { into: Some(into), does: Does::New { .. }, args } = &mut line.step {
            if matches!(parts.get(into).map(|p| &p.ty), Some(Type::Tuple(_))) {
                let what = Make::Tuple(std::mem::take(args));
                line.step = Step::Make { into: *into, what };
            }
        }

        if let Step::Name { into, place } = &mut line.step {
            if let Some(at) = parts.get(into).and_then(|part| part.position) {
                if matches!(parts.get(&place.root).map(|p| &p.ty), Some(Type::Tuple(_))) {
                    place.path = vec![crate::steps::Link::Part(at)];
                }
            }
        }
        for block in line.step.below_mut() {
            fields(parts, block);
        }
    }
}

/// Borrow an already checked path for writing, with its original key and index slots.
fn borrow(slots: &mut Vec<Kept>, target: Slot, out: &mut Vec<Line>) -> Slot {
    let mut chain = Vec::new();
    let mut root = target;

    for line in out.iter().rev() {
        if slots[root].kind != crate::steps::Kind::Projected {
            break;
        }
        if let Step::Name { into, place } = &line.step {
            if *into == root {
                chain.push((root, place.clone(), line.span));
                root = place.root;
            }
        }
    }

    for (slot, mut place, span) in chain.into_iter().rev() {
        place.root = root;
        root = slots.len();
        slots.push(slots[slot].clone());
        let step = Step::Name { into: root, place };
        out.push(Line { number: 0, step, span });
    }
    root
}

/// A mutable borrow need not last while the arguments read the same owner.
fn later(parts: &BTreeMap<Slot, Packed>, slots: &mut Vec<Kept>, lines: &mut Vec<Line>) {
    for mut line in std::mem::take(lines) {
        for below in line.step.below_mut() {
            later(parts, slots, below);
        }
        let target = match &mut line.step {
            Step::Put { place, .. } => Some(&mut place.root),
            Step::Call { args, .. } | Step::Try { args, .. } => args.first_mut(),
            _ => None,
        };

        if let Some(slot) = target.filter(|s| parts.get(s).is_some_and(|p| p.late)) {
            *slot = borrow(slots, *slot, lines);
        }
        lines.push(line);
    }
}

/// A body with worker calls prepared, before computing lifetimes and line numbers.
pub(super) fn prepare(function: &Function, slots: Vec<Kept>, lines: Vec<Line>) -> Body {
    let mut body = Body { slots, lines };
    for parts in [&function.packed, &function.inline_parts] {
        if parts.is_empty() {
            continue;
        }

        for (&slot, part) in parts {
            let kept = &mut body.slots[slot];
            kept.ty = part.ty.clone();
            if !part.projected {
                kept.is_own = true;
                kept.kind = crate::steps::Kind::Packed;
            } else if kept.ty.is_container()
                || matches!(kept.ty, Type::Class(..))
                || matches!(kept.ty, Type::Tuple(_)) && kept.ty.can_change()
            {
                kept.is_part = true;
                kept.kind = crate::steps::Kind::Projected;
            }
        }
        fields(parts, &mut body.lines);
        if parts.values().any(|p| p.late) {
            later(parts, &mut body.slots, &mut body.lines);
        }
    }

    if !function.inline_parts.is_empty()
        || function.worker_calls.iter().any(|c| c.payload.is_some())
    {
        deliver(function, &mut body.slots, &mut body.lines, &mut Threads::default());
    }
    body
}
