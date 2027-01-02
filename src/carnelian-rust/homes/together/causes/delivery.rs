//! Concrete errors escaping a synchronous job, before conversion to a family.

use std::collections::{BTreeMap, BTreeSet};

use crate::homes::together::workers;
use crate::homes::{Graph, Reach};
use crate::program::{Escapes, Program};
use crate::source::Span;
use crate::steps::{Body, Does, Kind, Line, Slot, Step};
use crate::types::builtins::family;
use crate::types::Type;

use super::origins::Origins;

/// The name of a producer whose caller needs the error family reconstructed.
fn producer(body: &Body, job: &Line) -> Option<String> {
    let Step::Try { does, error, .. } = &job.step else { return None };
    let Kind::Error(errors) = &body.slots[*error].kind else { return None };
    let [kind] = errors.as_slice() else { return None };
    family(kind)?;
    does.name()
}

/// The last call of a synchronous block runs in the caller.
fn targets(body: &Body, work: &mut BTreeSet<String>) {
    for line in Graph::new(body).lines {
        let mut jobs = Vec::new();
        match &line.step {
            Step::Together(lines) if !line.step.waits() => jobs.extend(lines.iter().rev().skip(1)),
            Step::Batch { work, waits: false, .. } => crate::steps::row_failures(work, &mut jobs),
            _ => continue,
        }
        work.extend(jobs.into_iter().filter_map(|job| producer(body, job)));
    }
}

/// The origin of one failure that leaves the job.
fn source(body: &Body, slot: Slot) -> Option<&str> {
    let value = &body.slots[slot];
    match &value.kind {
        Kind::Error(names) => match names.as_slice() {
            [one] => Some(one),
            _ => None,
        },
        _ => value.ty.key(),
    }
}

/// The local facts of a function, before joining in its callees.
#[derive(Default)]
pub(super) struct Plan {
    pub concrete: BTreeSet<usize>,
    pub errors: Escapes,
    pub calls: BTreeMap<String, Span>,
    pub site: Option<Span>,
}

/// An error constructor whose fields are independent at its exit.
fn fields(
    program: &Program,
    reach: &Reach,
    body: &Body,
    line: &Line,
    class: &str,
) -> Result<(), String> {
    let reason = || format!("`{class}` may keep data on this thread");
    let one =
        program.classes.iter().find(|c| c.is_error && c.name.path == class).ok_or_else(reason)?;
    if one.parent.is_some() || one.maker.is_some() {
        return Err(reason());
    }

    for field in &one.fields {
        if !workers::value_field(&field.ty)
            && !matches!(&field.ty, Type::List(item) if workers::value_field(item))
        {
            return Err(format!("`{class}.{}` cannot cross threads", field.name));
        }
    }

    if let Err(at) = workers::error_fields(program, reach, body, line) {
        let field = at.and_then(|i| one.fields.get(i));
        let path = field.map(|f| format!("{class}.{}", f.name));
        let path = path.as_ref().or_else(|| program.causes.local.get(class));
        let name = path.map_or(class, String::as_str);
        return Err(format!("`{name}` may still be held elsewhere"));
    }
    Ok(())
}

/// The module, function and error definitions at the current exit.
struct Here<'a> {
    program: &'a Program,
    reach: &'a Reach,
    body: &'a Body,
    origins: Origins<'a>,
}

impl Here<'_> {
    /// Every alternative of an escaping error, including the errors caught before a replacement.
    fn failure(&self, plan: &mut Plan, first: Slot, site: Span) -> Result<(), String> {
        let mut todo = vec![first];
        let mut seen = BTreeSet::new();
        while let Some(slot) = todo.pop() {
            if !seen.insert(slot) {
                continue;
            }

            let ty = source(self.body, slot).unwrap_or("error");
            let name = family(ty).unwrap_or(ty);
            if matches!(ty, "ParseError" | "IoError") {
                continue;
            }

            let unknown = || format!("the `{name}` raised here could come from outside this job");
            if let Some(from) = self.origins.predecessors(slot) {
                if from.is_empty() {
                    return Err(unknown());
                }
                todo.extend(from);
                continue;
            }

            let line = *self.origins.definitions.get(&slot).ok_or_else(unknown)?;
            match &line.step {
                Step::Try { does, .. } => {
                    plan.calls.insert(does.name().ok_or_else(unknown)?, site);
                }

                Step::Call { does: Does::Because, args, .. } if family(ty).is_some() => {
                    self.cause(plan, name, args, line, &mut todo)?;
                    todo.push(args[0]);
                }

                Step::Call { does: Does::New { class, .. }, .. } => {
                    if family(class).is_none() {
                        fields(self.program, self.reach, self.body, line, class)?;
                        plan.errors.payloads.insert(class.clone());
                    }
                }

                _ => return Err(unknown()),
            }
        }
        self.origins.independent(self.body, seen)
    }

    /// A cause with a declared portable type or a family whose payload must be traced.
    fn cause(
        &self,
        plan: &mut Plan,
        name: &str,
        args: &[Slot],
        line: &Line,
        todo: &mut Vec<Slot>,
    ) -> Result<(), String> {
        let Some(&slot) = args.get(1) else { return Ok(()) };
        let current = self.origins.records(args[0]);
        if !current.is_disjoint(&self.origins.records(slot)) {
            return Err(format!("`{name}` and `{name}.cause` may be the same error"));
        }

        let kind = source(self.body, slot).unwrap_or("unknown");
        if family(kind).is_some() {
            todo.push(slot);
            return Ok(());
        }

        if matches!(kind, "IoError" | "ParseError") && !self.program.causes.local.contains_key(kind)
        {
            plan.concrete.insert(line.span.start);
        } else {
            return Err(format!(
                "`{name}.cause` may contain `{kind}`, which cannot be handed to another thread"
            ));
        }
        Ok(())
    }
}

impl Plan {
    /// The failures a caller can receive directly or through another function.
    fn check(program: &Program, reach: &Reach, body: &Body) -> Self {
        let mut plan = Self::default();
        let origins = match Origins::new(body) {
            Ok(known) => known,
            Err((span, why)) => {
                plan.errors.problem = Some(why);
                plan.site = Some(span);
                return plan;
            }
        };

        let here = Here { program, reach, body, origins };
        for &(slot, span) in &here.origins.exits {
            if let Err(why) = here.failure(&mut plan, slot, span) {
                plan.errors.problem = Some(why);
                plan.site = Some(span);
                break;
            }
        }
        plan
    }
}

/// Collect each function once, including those that this module only exports.
pub(super) fn prepare(program: &mut Program, reach: &Reach, bodies: &[(String, Body)]) {
    let mut names = BTreeSet::new();
    let mut plans = BTreeMap::new();
    for (name, body) in bodies {
        targets(body, &mut names);
        let mut plan = Plan::check(program, reach, body);
        if !plan.concrete.is_empty() {
            plan.errors.typed.insert(name.clone());
        }
        plans.insert(name.clone(), plan);
    }
    super::summaries::settle(program, plans, names);
}
