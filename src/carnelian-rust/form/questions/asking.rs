//! `?` in place of a `match` that only hands an error on.

use std::collections::HashMap;

use crate::form::inline::{count_value, holds, put_in, takes_any};
use crate::form::questions::Known;
use crate::form::rust::{Arm, Expr, Stmt, StmtKind};

/// Asks with `?` in these lines, where the caller gets the error.
pub fn asking(lines: &mut Vec<Stmt>, known: &Known) {
    for line in lines.iter_mut() {
        line.kind.blocks_mut().into_iter().for_each(|below| asking(below, known));
        line.kind.values_mut().into_iter().for_each(|value| inside(value, known));
    }

    let mut at = 0;
    while at + 1 < lines.len() {
        if let Some(kind) = asked(&lines[at].kind, &lines[at + 1].kind, known) {
            lines[at].kind = kind;
            lines.remove(at + 1);
        }
        at += 1;
    }
}

/// Gives the caller what a call gave, in place of `Ok(call?)`, where nothing turns its error into another one.
pub fn handing(lines: &mut [Stmt], known: &Known) {
    if !known.cases.is_empty() {
        return;
    }
    for line in lines {
        line.kind.blocks_mut().into_iter().for_each(|below| handing(below, known));
        let StmtKind::Return(Some(value)) = &mut line.kind else { continue };
        let Expr::Call { function, args } = &*value else { continue };

        if let (true, [Expr::Try(made)]) = (function == "Ok", args.as_slice()) {
            *value = (**made).clone();
        }
    }
}

/// The lines in a value. What a closure raises does not go to the caller of the function.
fn inside(value: &mut Expr, known: &Known) {
    if matches!(value, Expr::Function { .. }) {
        return;
    }
    if let Some(lines) = value.lines_mut() {
        asking(lines, known);
    }
    value.all_parts_mut().into_iter().for_each(|part| inside(part, known));
}

/// `let result = made; match result { Ok(value) => good, Err(error) => return Err(...) }` as one line.
fn asked(line: &StmtKind, next: &StmtKind, known: &Known) -> Option<StmtKind> {
    let StmtKind::Let { mutable: false, name: result, value: Some(made), .. } = line else {
        return None;
    };
    let StmtKind::Match { takes, subject: Expr::Name(subject), arms, .. } = next else {
        return None;
    };
    let [good, bad] = arms.as_slice() else { return None };
    if subject != result || good.guard.is_some() || bad.guard.is_some() {
        return None;
    }

    let error = bad.pattern.strip_prefix("Err(")?.strip_suffix(')')?;
    let made = match raised(bad, known)? {
        Expr::Name(name) if name == error => made.clone(),
        mut raised if fits(made, &raised, error, known) => {
            let names = said(&raised);
            let name = match names.get(error) {
                None => "_",
                Some(1) if !names.contains_key("error") => "error",
                Some(_) => error,
            };
            put_in(&mut raised, error, Expr::name(name));
            let params = vec![name.to_owned()];
            let making = Expr::Closure { params, value: Box::new(raised) };
            made.clone().method("map_err", vec![making])
        }
        _ => return None,
    };

    let made = Expr::Try(Box::new(made));
    match (good.pattern.as_str(), good.body.as_slice(), takes) {
        ("Ok(_)", [], None) => Some(StmtKind::Value(made)),
        ("Ok(value)", [Stmt { kind: StmtKind::Last(value), .. }], Some(takes)) => {
            let mut value = value.clone();
            if said(&value).get("value") != Some(&1) {
                return None;
            }
            put_in(&mut value, "value", made);
            given(takes, value)
        }
        _ => None,
    }
}

/// The line that gives a value to what `takes` it, such as `let name = `.
fn given(takes: &str, value: Expr) -> Option<StmtKind> {
    let place = takes.trim().strip_suffix('=')?.trim();
    let is_part = |one: char| one.is_alphanumeric() || one == '_' || one == '#';
    let is_name = |text: &str| text.chars().all(is_part);

    let Some(name) = place.strip_prefix("let ") else {
        return is_name(place).then(|| StmtKind::Assign { place: Expr::name(place), value });
    };
    let (mutable, name) = match name.strip_prefix("mut ") {
        Some(name) => (true, name),
        None => (false, name),
    };
    let (kept, value) = (name.to_owned(), Some(value));
    is_name(name).then_some(StmtKind::Let { mutable, name: kept, ty: None, value })
}

/// The error that the lines for a failed call give to the caller, if they do nothing else.
fn raised(bad: &Arm, known: &Known) -> Option<Expr> {
    let (last, before) = bad.body.split_last()?;
    let StmtKind::Return(Some(Expr::Call { function, args })) = &last.kind else { return None };
    let [given] = args.as_slice() else { return None };
    if function != "Err" {
        return None;
    }

    let mut raised = match given {
        Expr::Call { function, args } if known.cases.contains(function) => args.first()?.clone(),
        given => given.clone(),
    };
    for line in before.iter().rev() {
        let StmtKind::Let { mutable: false, name, value: Some(value), .. } = &line.kind else {
            return None;
        };
        if said(&raised).get(name) != Some(&1) || !is_first(&raised, name) {
            return None;
        }
        put_in(&mut raised, name, value.clone());
    }
    Some(raised)
}

/// Whether nothing else is worked out before a name in a value.
fn is_first(value: &Expr, name: &str) -> bool {
    if let Expr::Name(one) = value {
        return one == name;
    }
    let parts = value.parts().unwrap_or_default();
    parts.first().is_some_and(|part| is_first(part, name))
}

/// Whether a closure can make this error: nothing is open by then, it leaves nowhere, and it takes nothing
/// away that others need.
fn fits(made: &Expr, raised: &Expr, error: &str, known: &Known) -> bool {
    let mut names = said(raised);
    names.remove(error);

    // What the call may still change cannot be looked at.
    let there = said(made);
    if holds(made) || (changes(made) && names.keys().any(|name| there.contains_key(name))) {
        return false;
    }

    names.retain(|name, _| !known.copied.contains(name));
    stays(raised) && !takes_any(raised, &names)
}

/// Whether a value asks to change something.
fn changes(value: &Expr) -> bool {
    let is_here = match value {
        Expr::BorrowMut(_) => true,
        Expr::Written(parts) => {
            parts.iter().any(|part| part.as_ref().is_ok_and(|text| text.contains("&mut")))
        }
        _ => false,
    };
    is_here || value.parts().is_none_or(|parts| parts.into_iter().any(changes))
}

/// Whether a value never leaves for somewhere else, and waits for nothing.
fn stays(value: &Expr) -> bool {
    let is_way = matches!(value, Expr::Await(_) | Expr::Try(_) | Expr::Return(_));
    !is_way && value.parts().is_some_and(|parts| parts.into_iter().all(stays))
}

/// How often each name is said in a value.
fn said(value: &Expr) -> HashMap<String, usize> {
    let mut names = HashMap::new();
    count_value(value, &mut names);
    names
}
