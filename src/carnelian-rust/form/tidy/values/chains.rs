//! Chains of methods without a step that copies what is copied anyway.

use std::collections::{HashMap, HashSet};

use crate::form::inline::holds;
use crate::form::rust::{Expr, Helper, Stmt, StmtKind};
use crate::form::tidy::going::{times, values_in};

/// The end of a chain, if it can be shorter. `lists` are the names of lists.
pub fn once(value: &Expr, lists: &HashSet<String>) -> Option<Expr> {
    let Expr::Method { on, name, args } = value else { return None };
    match (name.as_str(), args.as_slice()) {
        // A field that is a text gives another one by itself.
        ("to_owned", []) => {
            let text = asked(on, &["as_str"])?;
            matches!(text, Expr::Field { .. }).then(|| text.clone().method("clone", vec![]))
        }

        // A text that is only looked at needs no copy.
        ("as_str", []) => {
            let is_text =
                |text: &Expr| matches!(text, Expr::Text(_)) || asked(text, &["as_str"]).is_some();
            let text = asked(on, &["to_owned"]).filter(|text| is_text(text));
            let copy = asked(on, &["clone"]).map(|text| text.clone().method("as_str", vec![]));
            text.cloned().or(copy)
        }

        // What was made right here is nobody else's.
        ("clone", []) => {
            matches!(&**on, Expr::Method { name, .. } if name == "map").then(|| (**on).clone())
        }
        ("to_vec", []) => is_new(on).then(|| (**on).clone()),
        ("join", [Expr::Text(between)]) => {
            let part = asked(on, &["to_vec"]).filter(|part| is_slice(part))?;
            Some(part.clone().method("join", vec![Expr::Text(between.clone())]))
        }

        ("map", [each]) => cloned(on, each),
        ("collect", []) => {
            let all = asked(asked(on, &["cloned", "copied"])?, &["iter"])?;
            is_list(all, lists).then(|| all.clone().method("to_vec", vec![]))
        }
        _ => None,
    }
}

/// Whether a value is a list that was made right here.
fn is_new(value: &Expr) -> bool {
    match value {
        Expr::Items(_) => true,
        Expr::Method { name, .. } => matches!(name.as_str(), "collect" | "to_vec"),
        Expr::Written(parts) => {
            matches!(parts.last(), Some(Ok(text)) if text.ends_with(".collect::<Vec<_>>()"))
        }
        _ => false,
    }
}

/// What one of these methods is called on, which takes nothing else.
fn asked<'a>(value: &'a Expr, names: &[&str]) -> Option<&'a Expr> {
    match value {
        Expr::Method { on, name, args } if args.is_empty() && names.contains(&name.as_str()) => {
            Some(on)
        }
        _ => None,
    }
}

/// `.cloned()` for `.map(|one| one.clone())`, and for the same with texts behind `.map(String::as_str)`.
fn cloned(on: &Expr, each: &Expr) -> Option<Expr> {
    let Expr::Closure { params, value } = each else { return None };
    let Expr::Method { on: item, name: copies, args } = &**value else { return None };
    let is_item =
        matches!((&**item, params.as_slice()), (Expr::Name(one), [param]) if one == param);
    if !is_item || !args.is_empty() {
        return None;
    }

    let from = match (on, copies.as_str()) {
        (Expr::Method { on: from, name, args }, "to_owned") if name == "map" => {
            let is_text = matches!(args.as_slice(), [Expr::Name(one)] if one == "String::as_str");
            is_text.then_some(&**from)?
        }
        (on, "clone") => on,
        _ => return None,
    };
    asked(from, &["iter"])?;
    Some(from.clone().method("cloned", vec![]))
}

/// Whether a value is a list, as far as its name says that.
fn is_list(value: &Expr, lists: &HashSet<String>) -> bool {
    match value {
        Expr::Name(name) => lists.contains(name),
        value => is_slice(value) || asked(value, &["borrow"]).is_some_and(|of| is_list(of, lists)),
    }
}

/// Whether a value is a part of a list that stays where it is.
fn is_slice(value: &Expr) -> bool {
    matches!(value, Expr::Help { helper: Helper::Slice, .. })
}

/// Whether a line gives another value to this name, which it does once all else is over.
fn is_set(line: &Stmt, name: &str) -> usize {
    usize::from(
        matches!(&line.kind, StmtKind::Assign { place: Expr::Name(place), .. } if place == name),
    )
}

/// A line that goes through a copy of a part of a list goes through the part itself, unless it says the name
/// of the list once more.
pub fn looks_there(line: &mut Stmt) {
    let whole = line.clone();
    for value in line.kind.values_mut() {
        values_in(value, &mut |one| {
            let Some(part) = asked(one, &["iter"]).and_then(|copy| asked(copy, &["to_vec"])) else {
                return;
            };
            let mut names: HashMap<String, usize> = HashMap::new();
            values_in(&mut part.clone(), &mut |one| {
                if let Expr::Name(name) = one {
                    *names.entry(name.clone()).or_default() += 1;
                }
            });

            let is_only = |(name, count): (&String, &usize)| {
                name.contains("::")
                    || times(std::slice::from_ref(&whole), name) == *count + is_set(&whole, name)
            };
            if is_slice(part) && !holds(part) && names.iter().all(is_only) {
                *one = part.clone().method("iter", vec![]);
            }
        });
    }
}
