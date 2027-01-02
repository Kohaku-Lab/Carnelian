//! One calling convention per result that leaves its worker.

use std::collections::BTreeMap;

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::together::local;
use crate::homes::together::workers::{handles, trees, Entries};
use crate::homes::{Graph, Reach, Summaries};
use crate::program::{Function, Packed, Program, RustName, WorkerCall};
use crate::steps::{Body, Does, Line, Make, Slot, Step, Way};
use crate::types::Type;

/// A job hands over its return, not the list eventually collected by its caller.
fn jobs(body: &Body) -> Vec<&Line> {
    let mut all = Vec::new();
    let lines = Graph::new(body).lines;
    let mut callbacks = BTreeMap::new();

    for origin in &lines {
        let Step::Make { what: Make::Closure { body, once: true, .. }, into } = &origin.step else {
            continue;
        };
        if let Some(Line { step: Step::Leave { to: Way::Caller, with: Some(slot) }, .. }) =
            body.last()
        {
            callbacks.insert(*into, (body, *slot, *origin));
        }
    }

    let outside = (!callbacks.is_empty()).then(|| handles::exposed(body, &lines));
    for line in &lines {
        match &line.step {
            Step::Together(calls) if !line.step.waits() => {
                all.extend(calls.iter().rev().skip(1).rev());
            }
            Step::Batch { waits: false, work, .. } => {
                let Some(last) = work.last() else { continue };
                if let Some(slot) = last.step.arg(1) {
                    all.extend(producer(work, slot));
                }
            }

            Step::Call { does: Does::Crate(call), args, into } if matches!(&call.name, RustName::Path(p) if p == "std::thread::spawn") =>
            {
                if outside
                    .as_ref()
                    .is_some_and(|slots| into.is_some_and(|slot| slots.contains(&slot)))
                {
                    continue;
                }

                if let Some(&(body, slot, closure)) = args.first().and_then(|i| callbacks.get(i)) {
                    all.push(producer(body, slot).unwrap_or(closure));
                }
            }
            _ => {}
        }
    }
    all
}

/// The call that supplied this slot, before any change into a local handle.
fn producer(lines: &[Line], mut slot: Slot) -> Option<&Line> {
    for line in lines.iter().rev() {
        match &line.step {
            Step::Call { into: Some(into), does: Does::Holds, args } if *into == slot => {
                slot = args[0];
            }

            Step::Call { into: Some(into), does: Does::Function { .. }, .. }
            | Step::Try { into: Some(into), does: Does::Function { .. }, .. }
                if *into == slot =>
            {
                return Some(line)
            }
            _ => {}
        }
    }
    None
}

/// Returns that can be delivered directly without sending a local handle.
struct Returns<'a> {
    program: &'a Program,
    functions: BTreeMap<&'a str, (&'a Function, &'a Body)>,
    reach: &'a Reach,
    summaries: &'a Summaries,
}

impl Entries {
    /// One private function can borrow its inputs and hand over its result at the same time.
    fn returning(
        &mut self,
        f: &Function,
        payload: &Type,
        packed: BTreeMap<Slot, Packed>,
    ) -> String {
        let name = &f.name;
        let worker = self.made.entry(name.clone()).or_insert_with(|| {
            let mut worker = super::forward::make(f, name, &mut self.names);
            if self.functions.contains_key(name) {
                self.pending.push(name.clone());
            } else {
                worker.params.clone_from(&f.params);
                worker.vars.clone_from(&f.vars);
            }

            worker.gives_own = Some(Box::new(payload.clone()));
            worker.packed = packed;
            worker
        });
        worker.name.clone()
    }

    /// All three forms of a job use the same proof and request the same private entry.
    pub(super) fn results(
        &mut self,
        program: &mut Program,
        reach: &Reach,
        bodies: &[(String, Body)],
        summaries: &Summaries,
    ) {
        let functions = program
            .functions
            .iter()
            .zip(bodies)
            .map(|(f, (_, body))| (f.name.as_str(), (f, body)))
            .collect();
        let returns = Returns { program, functions, reach, summaries };
        let mut deliveries = Vec::new();
        for (_, body) in bodies {
            let mut calls = Vec::new();
            let mut inline = BTreeMap::new();
            for line in jobs(body) {
                if let Step::Make { what: Make::Closure { body: lines, gives, .. }, .. } =
                    &line.step
                {
                    if local(reach, gives, false).is_some() {
                        returns.inline(self, body, lines, line, &mut inline);
                    }
                    continue;
                }

                let Some((original, entry, ty)) = returns.request(self, line) else { continue };
                let text = format!(
                    "`{original}` hands its result back to the caller by move; no data copy"
                );
                self.costs.push((line.span, text));
                let target = self
                    .made
                    .get(&original)
                    .or_else(|| returns.functions.get(original.as_str()).map(|(f, _)| *f));
                let views = target
                    .into_iter()
                    .flat_map(|f| &f.params)
                    .enumerate()
                    .filter_map(|(at, p)| p.is_view.then_some(at))
                    .collect();
                calls.push(WorkerCall {
                    site: line.span,
                    original,
                    entry,
                    views,
                    payload: Some(ty),
                });
            }
            deliveries.push((calls, inline));
        }

        for (f, (results, inline)) in program.functions_mut().zip(deliveries) {
            f.worker_calls.extend(results);
            f.inline_parts = inline;
        }
    }
}

impl Returns<'_> {
    /// A value constructed directly in a callback has no named function to specialize.
    fn inline(
        &self,
        entries: &mut Entries,
        body: &Body,
        lines: &[Line],
        line: &Line,
        packed: &mut BTreeMap<Slot, Packed>,
    ) {
        let members =
            match trees::independent(self.program, body, self.reach, lines, None, line.span) {
                Ok(members) => members,
                Err(issue) => {
                    let text = format!(
                        "this job cannot hand its result to another thread: {}",
                        issue.reason
                    );

                    let error = Diagnostic::new(Kind::Type, issue.span, text);
                    entries.rejected.push(error.or("instead", issue.repair));
                    return;
                }
            };

        if let Some(parts) = members.pack(body, |ty| self.data(ty, &mut Vec::new())) {
            packed.extend(parts);
            let text = "this job hands its result back to the caller by move; no data copy";
            entries.costs.push((line.span, text.into()));
        }
    }

    /// Select the return representation only for calls that leave the caller's thread.
    fn request(&self, entries: &mut Entries, line: &Line) -> Option<(String, String, Type)> {
        let (Step::Call { does, .. } | Step::Try { does, .. }) = &line.step else { return None };
        let Does::Function { name, .. } = does else { return None };
        let &(f, body) = self.functions.get(name.as_str())?;

        if local(self.reach, &f.gives, false).is_none()
            || f.lent.is_some()
            || f.is_async
            || f.yields
            || f.is_local
            || !f.decorators.is_empty()
            || !f.generics.is_empty()
        {
            return None;
        }

        if let Some(own) = f.gives_own.as_deref() {
            return Some((name.clone(), name.clone(), own.clone()));
        }

        let summary = self.summaries.get(name)?;
        let result = trees::independent(
            self.program,
            body,
            self.reach,
            &body.lines,
            Some(summary),
            line.span,
        );

        let members = result
            .map_err(|issue| {
                let text =
                    format!("`{name}` cannot hand its result to another thread: {}", issue.reason);
                let error = Diagnostic::new(Kind::Type, issue.span, text);
                entries.rejected.push(error.or("instead", issue.repair));
            })
            .ok()?;

        let payload = self.data(&f.gives, &mut Vec::new())?;
        let packed = if payload != f.gives {
            members.pack(body, |ty| self.data(ty, &mut Vec::new()))?
        } else {
            BTreeMap::new()
        };

        let entry = entries.returning(f, &payload, packed);
        Some((name.clone(), entry, payload))
    }

    /// A tree travels as values, with an ordinary record represented by its fields in order.
    fn data(&self, ty: &Type, path: &mut Vec<Type>) -> Option<Type> {
        if local(self.reach, ty, true).is_none() {
            return Some(ty.clone());
        }
        if path.contains(ty) {
            return None;
        }

        path.push(ty.clone());
        let mut part = |ty: &Type| {
            let data = self.data(ty, path)?;
            let direct = local(self.reach, ty, false).is_none();
            Some(if direct { data } else { Type::Own(Box::new(data)) })
        };

        let data = match ty {
            Type::Tuple(parts) => Type::Tuple(parts.iter().map(part).collect::<Option<_>>()?),
            Type::List(item) => Type::List(Box::new(part(item)?)),
            Type::Dict(key, item) if local(self.reach, key, false).is_none() => {
                Type::Dict(key.clone(), Box::new(part(item)?))
            }

            Type::Class(name, args) if args.is_empty() => {
                let mut classes = self.program.classes.iter().chain(&self.program.others);
                let class = classes.find(|c| c.name.path == name.path)?;
                if class.parent.is_some() || class.maker.is_some() || class.ordered_fields() {
                    return None;
                }
                let fields = class.fields.iter().map(|f| part(&f.ty)).collect::<Option<_>>()?;
                Type::Tuple(fields)
            }
            _ => return None,
        };

        path.pop();
        Some(data)
    }
}
