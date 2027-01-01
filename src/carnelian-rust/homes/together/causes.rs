//! Error fields and possible cause chains that must stay on one thread.

use crate::homes::Reach;
use crate::program::{Causes, Program};
use crate::steps::{Body, Does, Kind, Line, Step};
use crate::types::builtins::ERRORS;
use crate::types::Type;

/// Collects every concrete cause before checking the workers of any function.
pub fn causes(program: &mut Program, reach: &Reach, bodies: &[(String, Body)]) {
    let causes = &mut program.causes;
    causes.portable.extend(ERRORS.map(str::to_owned));
    for class in program.classes.iter().chain(&program.others).filter(|one| one.is_error) {
        let name = &class.name.path;
        causes.edges.entry(name.clone()).or_default();

        // One in whose place this may stand has it inside, and both keep a cause in the same way.
        if let Some(above) = class.parent.as_ref().filter(|of| program.asks.used.contains(*of)) {
            causes.edges.entry(above.clone()).or_default().insert(name.clone());
            causes.edges.entry(name.clone()).or_default().insert(above.clone());
        }

        for field in &class.fields {
            let path = format!("{name}.{}", field.name);
            if super::local(reach, &field.ty, false).is_some() {
                causes.local.insert(name.clone(), path);
                break;
            }

            field_types(causes, reach, name, &field.ty, &path);
        }
    }

    for (_, body) in bodies {
        edges(causes, body, &body.lines);
    }
    family_causes(program);
    let causes = &mut program.causes;
    for kept in causes.edges.values().flatten() {
        if !causes.edges.contains_key(kept) && !causes.portable.contains(kept) {
            causes.local.insert(kept.clone(), kept.clone());
        }
    }
    causes.settle();
}

/// An explicit `from` on a family belongs to the concrete error retrieved from it.
fn family_causes(program: &mut Program) {
    let families = program.causes.caused.iter().chain(&program.causes.cleared);
    let families: Vec<_> = families.filter_map(|s| crate::types::builtins::family(s)).collect();
    if families.is_empty() {
        return;
    }

    let classes = program.classes.iter().chain(&program.others);
    for class in classes.filter(|one| one.is_error) {
        let name = &class.name.path;
        let applies =
            |family: &&str| *family == "Exception" || program.error_family(name) == Some(*family);
        if let Some(family) = families.iter().find(|family| applies(family)) {
            let causes = &mut program.causes;
            causes.caused.insert(name.clone());
            causes.cleared.insert(name.clone());
            causes.local.insert(name.clone(), (*family).to_owned());
        }
    }
}

/// Includes errors nested in directly stored values and record fields.
fn field_types(causes: &mut Causes, reach: &Reach, name: &str, field: &Type, path: &str) {
    let mut todo = vec![field.clone()];
    let mut seen = Vec::new();
    while let Some(ty) = todo.pop() {
        match ty.held() {
            Type::Class(other, _) if other.is_error => {
                causes.edges.entry(name.to_owned()).or_default().insert(other.path.clone());
            }
            Type::Rust(_) | Type::Param(_) => {
                causes.local.insert(name.to_owned(), path.to_owned());
            }

            _ if !seen.contains(&ty) => {
                todo.extend(reach.exactly(&ty));
                seen.push(ty);
            }
            _ => {}
        }
    }
}

/// Replacement errors, including all alternatives in an `except` or a fallible call.
fn edges(causes: &mut Causes, body: &Body, lines: &[Line]) {
    for line in lines {
        for below in line.step.below() {
            edges(causes, body, below);
        }

        let Step::Call { does: Does::Because, args, .. } = &line.step else { continue };
        let Type::Class(name, _) = &body.slots[args[0]].ty else { continue };

        let Some(&cause) = args.get(1) else {
            causes.cleared.insert(name.path.clone());
            continue;
        };

        causes.caused.insert(name.path.clone());
        let cause = &body.slots[cause];
        let names: Vec<String> = match &cause.kind {
            Kind::Error(names) => names.clone(),
            _ => cause.ty.key().map(str::to_owned).into_iter().collect(),
        };

        causes.edges.entry(name.path.clone()).or_default().extend(names);
    }
}

/// What is said of a job whose error may hold something that stays on one thread.
pub(super) fn blocked(program: &Program, body: &Body, step: &Step) -> Option<String> {
    let Step::Try { error, .. } = step else { return None };
    let Kind::Error(errors) = &body.slots[*error].kind else { return None };
    for error in errors {
        let causes = &program.causes;
        if let Some(name) = crate::types::builtins::family(error) {
            return Some(format!(
                "`{name}` cannot cross threads; handle `{name}` inside the function"
            ));
        }
        let reason = match causes.local.get(error) {
            Some(path) => path,
            None if causes.edges.contains_key(error) || causes.portable.contains(error) => continue,
            None => error,
        };

        return Some(format!(
            "`{reason}` cannot cross threads; handle `{error}` inside the function"
        ));
    }
    None
}
