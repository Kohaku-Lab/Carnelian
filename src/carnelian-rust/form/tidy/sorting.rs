//! A list that is sorted by keys. It is empty meanwhile for whoever looks at it, unless nobody does.

use crate::form::rust::{Expr, Helper, Stmt, StmtKind};
use crate::form::tidy::going::{each_block, rename, times, values_in};

/// Sorts a list where it is, if nothing in between could look at it.
pub fn sorting(lines: &mut Vec<Stmt>) {
    each_block(lines, &mut |lines| {
        let mut at = 1;
        while at < lines.len() {
            match in_place(lines, at) {
                true => at = 1,
                false => at += 1,
            }
        }
    });
}

/// `let mut work = Vec::new(); move_all(list, work); let keys = ...; sort_by_keys(work, keys); move_all(work, list)`
/// without `work`.
fn in_place(lines: &mut Vec<Stmt>, at: usize) -> bool {
    let StmtKind::Let { name: work, value: Some(Expr::NoItems), .. } = &lines[at - 1].kind else {
        return false;
    };
    let Some((list, to)) = moved(&lines[at]) else { return false };
    if name_of(to) != Some(work) {
        return false;
    }

    let back = lines[at + 1..].iter().position(|line| {
        moved(line).is_some_and(|(from, to)| {
            name_of(from) == Some(work) && format!("{to:?}") == format!("{list:?}")
        })
    });
    let Some(back) = back.map(|back| at + 1 + back) else { return false };
    let between = &lines[at + 1..back];

    let is_sort = |line: &Stmt| {
        matches!(&line.kind, StmtKind::Value(Expr::Help { helper: Helper::SortByKeys, .. }))
    };
    if !between.last().is_some_and(is_sort) || times(&lines[back + 1..], work) > 0 {
        return false;
    }

    let (work, list) = (work.clone(), list.clone());
    let is_hidden = match name_of(&list) {
        // Nobody else can look at a variable that nobody names.
        Some(name) => times(between, name) == 0,
        None => match between {
            [keys, _] => makes_keys(keys, &work) && opened(&list).is_some(),
            _ => false,
        },
    };
    if !is_hidden {
        return false;
    }

    lines.remove(back);
    match name_of(&list) {
        Some(name) => rename(&mut lines[at + 1..back], &work, name),
        None => looks_into(&mut lines[at + 1..back], &work, &list),
    }
    lines.drain(at - 1..=at);
    true
}

/// The two lists of a line that moves everything from one to the other.
fn moved(line: &Stmt) -> Option<(&Expr, &Expr)> {
    match &line.kind {
        StmtKind::Value(Expr::Written(parts)) => match parts.as_slice() {
            [Ok(moves), Err(from), Ok(_), Err(to), ..] if moves == "crn::move_all(" => {
                Some((from, to))
            }
            _ => None,
        },
        _ => None,
    }
}

/// The variable that is lent here to be changed.
fn name_of(list: &Expr) -> Option<&String> {
    match list {
        Expr::BorrowMut(inner) => match &**inner {
            Expr::Name(name) => Some(name),
            _ => None,
        },
        _ => None,
    }
}

/// The pointer whose list is lent here to be changed: `x` of `&mut *x.borrow_mut()`.
fn opened(list: &Expr) -> Option<&Expr> {
    let Expr::BorrowMut(inner) = list else { return None };
    let Expr::Deref(inner) = &**inner else { return None };
    match &**inner {
        Expr::Method { on, name, args } if name == "borrow_mut" && args.is_empty() => {
            on.is_simple().then_some(on)
        }
        _ => None,
    }
}

/// Whether a line only makes keys, looks at nothing but the item of each, and gives keys that open nothing when
/// they are compared.
fn makes_keys(line: &Stmt, work: &str) -> bool {
    let StmtKind::Let { ty: Some(ty), value: Some(value), .. } = &line.kind else { return false };
    let words = ty.split(|one: char| !one.is_alphanumeric()).filter(|word| !word.is_empty());
    if !words.into_iter().all(|word| PLAIN.contains(&word)) {
        return false;
    }

    let Expr::Method { on: made, name: collect, .. } = value else { return false };
    let Expr::Method { on: items, name: map, args } = &**made else { return false };
    let Expr::Method { on: list, name: iter, .. } = &**items else { return false };
    let [Expr::Closure { params, value }] = args.as_slice() else { return false };
    let is_each = [collect, map, iter] == ["collect", "map", "iter"];

    is_each && is_name(list, |name| name == work) && looks_only_at(value, params)
}

/// Whether a value is such a name, or a reference to it.
fn is_name(value: &Expr, is_it: impl Fn(&String) -> bool) -> bool {
    let inner = match value {
        Expr::Borrow(inner) => inner,
        value => value,
    };
    matches!(inner, Expr::Name(name) if is_it(name))
}

/// Types whose values say all there is to compare.
const PLAIN: [&str; 7] = ["Option", "String", "Vec", "bool", "f64", "i64", "str"];

/// Whether a value opens nothing but these names, and runs nothing.
fn looks_only_at(value: &Expr, items: &[String]) -> bool {
    let each = |parts: &[&Expr]| parts.iter().all(|part| looks_only_at(part, items));
    match value {
        Expr::Int(_) | Expr::Float(_) | Expr::Bool(_) | Expr::Text(_) | Expr::Name(_) => true,
        Expr::Field { of, .. } => each(&[of]),
        Expr::Borrow(inner) | Expr::Deref(inner) | Expr::Not(inner) => each(&[inner]),
        Expr::Tuple(parts) => parts.iter().all(|part| looks_only_at(part, items)),
        Expr::Block { body, value } => body.is_empty() && each(&[value]),

        Expr::Method { on, name, args } if args.is_empty() => match name.as_str() {
            "borrow" => is_name(on, |name| items.contains(name)),
            "clone" | "to_owned" | "as_str" => each(&[on]),
            _ => false,
        },
        _ => false,
    }
}

/// Lets lines look into the list itself, and the last one sort it.
fn looks_into(lines: &mut [Stmt], work: &str, list: &Expr) {
    let Some(pointer) = opened(list).cloned() else { return };
    let looked = pointer.method("borrow", vec![]);

    for line in lines {
        let is_sort = matches!(line.kind, StmtKind::Value(_));

        for value in line.kind.values_mut() {
            values_in(value, &mut |one| match one {
                Expr::BorrowMut(inner)
                    if is_sort && matches!(&**inner, Expr::Name(name) if name == work) =>
                {
                    *one = list.clone();
                }
                Expr::Name(name) if !is_sort && name == work => *one = looked.clone(),
                _ => {}
            });
        }
    }
}
