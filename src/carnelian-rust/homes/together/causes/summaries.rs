//! The payloads reachable from a worker through local, recursive and imported calls.

use std::collections::{BTreeMap, BTreeSet};

use crate::program::{Escapes, Program};
use crate::source::Span;
use crate::types::short;

use super::delivery::Plan;

/// The local facts and the calls which may add more alternatives in another file.
fn seed(program: &mut Program, plans: &BTreeMap<String, Plan>) {
    for (name, plan) in plans {
        let mut errors = plan.errors.clone();
        if plan.site.is_some() {
            errors.problem = errors.problem.map(|why| format!("in `{name}`, {why}"));
        }
        errors.calls.extend(plan.calls.keys().cloned());
        program.causes.escapes.insert(name.clone(), errors);
        if let Some(span) = plan.site {
            program.causes.refused.insert(name.clone(), span);
        }
    }
}

/// Propagate changes to callers until recursive functions agree about every escape.
fn propagate(program: &mut Program, plans: &BTreeMap<String, Plan>) {
    let known = &mut program.causes.escapes;
    let mut callers = BTreeMap::<String, Vec<(String, Option<Span>)>>::new();
    let mut pending = BTreeSet::new();
    for (name, errors) in known.iter() {
        for called in &errors.calls {
            let span = plans.get(name).and_then(|p| p.calls.get(called)).copied();
            callers.entry(called.clone()).or_default().push((name.clone(), span));
            pending.insert(called.clone());
        }
    }

    while let Some(called) = pending.pop_first() {
        let Some(users) = callers.get(&called) else { continue };
        let errors = known.get(&called).cloned().unwrap_or_else(|| Escapes {
            problem: Some(format!("`{called}` may raise an error whose fields are unknown")),
            ..Escapes::default()
        });

        for (name, span) in users {
            let Some(to) = known.get_mut(name) else { continue };
            if to.problem.is_some() {
                continue;
            }

            if let Some(reason) = &errors.problem {
                to.problem = Some(reason.clone());
                if let Some(source) = program.causes.refused.get(&called).copied().or(*span) {
                    program.causes.refused.insert(name.clone(), source);
                }
                pending.insert(name.clone());
                continue;
            }

            let before = to.payloads.len() + to.typed.len();
            to.payloads.extend(errors.payloads.iter().cloned());
            to.typed.extend(errors.typed.iter().cloned());
            if to.payloads.len() + to.typed.len() != before {
                pending.insert(name.clone());
            }
        }
    }
}

/// A method may run wherever its parent or the trait it implements is called.
fn overrides(program: &Program, plans: &mut BTreeMap<String, Plan>) {
    for (method, class) in program.all_functions() {
        let name = crate::homes::name_of(&method.name, class);
        for target in crate::homes::above(program, method, class) {
            let plan = plans.entry(target.clone()).or_insert_with(|| Plan {
                errors: program.causes.escapes.get(&target).cloned().unwrap_or_default(),
                ..Plan::default()
            });
            plan.calls.insert(name.clone(), method.span);
        }
    }
}

/// Only worker calls require an adapter; all definitions supply the same summary to importers.
pub(super) fn settle(
    program: &mut Program,
    mut plans: BTreeMap<String, Plan>,
    jobs: BTreeSet<String>,
) {
    program.causes.delivery.clear();
    program.causes.refused.clear();
    program.causes.assignments.clear();
    program.causes.concrete.clear();
    overrides(program, &mut plans);
    seed(program, &plans);
    propagate(program, &plans);
    let causes = &mut program.causes;
    for (name, plan) in plans {
        if !plan.concrete.is_empty() {
            causes.assignments.insert(name, plan.concrete);
        }
    }

    for name in &jobs {
        let Some(errors) = causes.escapes.get_mut(name) else { continue };
        if errors.problem.is_some() {
            continue;
        }

        let public =
            program.others.iter().filter(|c| crate::program::is_public(short(&c.name.path)));
        let classes = program.classes.iter().chain(public);
        if let Some(ty) =
            errors.payloads.iter().find(|ty| !classes.clone().any(|c| c.name.path == **ty))
        {
            let why = if crate::program::is_public(short(ty)) {
                "not visible here"
            } else {
                "private to another file"
            };
            errors.problem = Some(format!("the job can raise `{}`, which is {why}", short(ty)));
            continue;
        }

        causes.delivery.insert(name.to_owned(), errors.payloads.clone());
        causes.needed.extend(errors.typed.iter().cloned());
    }

    for name in &causes.needed {
        if let Some(sites) = causes.assignments.get(name) {
            causes.concrete.extend(sites);
        }
    }
}
