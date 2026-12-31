//! A caller can supply either kind of cell to a view that leaves every cell with its owner.

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::lent::cells::fitting::unfit;
use crate::homes::lent::cells::origins::{origins, retained};
use crate::homes::lent::Lends;
use crate::homes::{Graph, Reach};
use crate::program::{CellView, Program, Views};
use crate::source::{SourceFile, Span};
use crate::steps::{Body, Line, Slot, Step};
use crate::types::Type;

/// A call that passes a collection to a view.
struct Passing {
    name: String,
    at: usize,
    slot: Slot,
    span: Span,
}

/// The parameters a file can call with cells stored in place, and where a call would lose one.
pub fn cells(
    program: &mut Program,
    file: &SourceFile,
    bodies: &[(String, Body)],
    lends: &Lends,
    reach: &Reach,
) -> Vec<Diagnostic> {
    let mut through = Vec::new();
    let mut calls = Vec::new();
    for (name, body) in bodies {
        let graph = Graph::new(body);
        let all = passing(&graph.lines);
        let views = program.views.entry(name.clone()).or_default();

        for (at, slot) in body.slots.iter().enumerate() {
            let ty = &slot.ty;
            if slot.given.is_none()
                || !slot.is_view
                || !matches!(ty, Type::List(_) | Type::Dict(..))
            {
                continue;
            }

            let mut view =
                CellView { id: (file.name.clone(), name.clone(), at), ..Default::default() };
            view.generic = matches!(ty, Type::List(item) | Type::Dict(_, item) if matches!(**item, Type::Param(_)));
            origins(body, &graph.lines, &mut view);
            if ty.has_own_parts() {
                view.generic = true;
            } else {
                retained(body, &graph.lines, &mut view, file, lends);
                unfit(body, &graph.lines, &mut view, reach, file);
            }

            let lends_it = lends.get(name).is_some_and(|l| l.contains(&at));
            if !ty.has_own_parts() && !lends_it && view.kept.is_none() {
                view.kept = Some((name.clone(), file.place(slot.site).line, "...".into()));
            }

            for call in all.iter().filter(|c| view.collections.contains(&c.slot)) {
                through.push((name.clone(), at, call.name.clone(), call.at));
            }
            views.insert(at, view);
        }

        for call in all {
            let ty = &body.slots[call.slot].ty;
            if ty.has_own_parts() {
                calls.push((call, ty));
            }
        }
    }
    forward(&mut program.views, &through);
    calls.into_iter().filter_map(|(call, ty)| request(program, call, ty)).collect()
}

/// Calls that hand on a view of a list or a dictionary.
fn passing(lines: &[&Line]) -> Vec<Passing> {
    let mut calls = Vec::new();
    for line in lines {
        let (does, args) = match &line.step {
            Step::Call { does, args, .. } | Step::Try { does, args, .. } => (does, args),
            _ => continue,
        };
        let Some(name) = does.name() else { continue };
        for &at in does.views() {
            calls.push(Passing { name: name.clone(), at, slot: args[at], span: line.span });
        }
    }
    calls
}

/// A view passed on to another inherits that parameter's retention and storage needs.
fn forward(views: &mut Views, edges: &[(String, usize, String, usize)]) {
    loop {
        let mut changed = false;
        for (name, at, target, pos) in edges {
            let Some(other) = views.get(target).and_then(|params| params.get(pos)).cloned() else {
                continue;
            };
            let Some(view) = views.get_mut(name).and_then(|params| params.get_mut(at)) else {
                continue;
            };

            let count = view.forwarded.len();
            view.forwarded.insert(other.id);
            view.forwarded.extend(other.forwarded);
            changed |= count != view.forwarded.len();

            if view.kept.is_none() && other.kept.is_some() {
                view.kept = other.kept;
                changed = true;
            }
            if view.unfit.is_none() && other.unfit.is_some() {
                view.unfit = other.unfit;
                changed = true;
            }
        }

        if !changed {
            break;
        }
    }
}

/// Points the caller to the line that would keep a cell, or requests one generic body.
fn request(program: &mut Program, call: Passing, ty: &Type) -> Option<Diagnostic> {
    let view = program.views.get(&call.name)?.get(&call.at)?;
    if let Some((who, line, what)) = &view.kept {
        let message = format!("`{who}` would keep an item of this {ty} on line {line}");
        let wrong = Diagnostic::new(Kind::Type, call.span, message);
        return Some(
            wrong
                .or("copy the item there", format!("clone({what})"))
                .or("let the collection have pointers", ty.with_pointers().to_string()),
        );
    }

    if let Some((who, line, why)) = view.unfit.as_ref().filter(|_| !view.generic) {
        let message = format!("`{who}` cannot have this {ty} so far: line {line} {why}");
        let wrong = Diagnostic::new(Kind::Type, call.span, message);
        return Some(
            wrong
                .or("say so in its first line", format!("view {ty}"))
                .or("let the collection have pointers", ty.with_pointers().to_string()),
        );
    }

    if !view.generic {
        program.needs.cells.insert(view.id.clone());
    }
    program.needs.cells.extend(view.forwarded.iter().cloned());
    None
}
