//! Which values go to where they are used.

use std::collections::{HashMap, HashSet};

use crate::form::inline::does::{changes, changes_any, does, holds, itself, may_stop, Does};
use crate::form::inline::said::count;
use crate::form::rust::{Expr, Helper, Stmt, StmtKind};

/// Puts values where they are used, in the lines of a function. `temporary` are the names that no program says.
pub fn inline(lines: &mut Vec<Stmt>, temporary: &HashSet<String>) {
    let mut said = HashMap::new();
    count(lines, &mut said);
    let once = |name: &String| said.get(name) == Some(&1) && temporary.contains(name);
    let once: HashSet<String> = said.keys().filter(|name| once(name)).cloned().collect();
    block(lines, &once);
}

/// The lines of one block, from the last to the first, so that what is put into a line can go on with it.
fn block(lines: &mut Vec<Stmt>, once: &HashSet<String>) {
    for line in lines.iter_mut() {
        line.kind.blocks_mut().into_iter().for_each(|below| block(below, once));
        line.kind.values_mut().into_iter().for_each(|value| inside(value, once));
        takes_name(&mut line.kind, once);
    }

    let mut at = lines.len();
    while at > 0 {
        at -= 1;
        let StmtKind::Let { mutable: false, name, value: Some(value), .. } = &lines[at].kind else {
            continue;
        };
        if !once.contains(name) {
            continue;
        }

        // What does nothing can wait for as long as it wants.
        let user = match does(value) {
            Does::Nothing => (at + 1..lines.len()).find(|line| finds(&lines[*line].kind, name)),
            _ => Some(at + 1).filter(|line| *line < lines.len()),
        };
        let Some(user) = user.filter(|user| fits(&lines[*user].kind, name, value)) else {
            continue;
        };

        let taken = lines.remove(at);
        if let StmtKind::Let { name, value: Some(value), .. } = taken.kind {
            put(&mut lines[user - 1].kind, &name, value);
        }
    }
}

/// Lets a loop call its items what the program calls them, where that is all that its first lines do.
fn takes_name(line: &mut StmtKind, once: &HashSet<String>) {
    let (item, body) = match line {
        StmtKind::For { pattern, body, .. } => (pattern, body),
        StmtKind::While { condition: Some(Expr::IsSome { name, .. }), body, .. } => (name, body),
        _ => return,
    };
    while let Some(StmtKind::Let { mutable, name, value: Some(Expr::Name(from)), .. }) =
        body.first().map(|line| &line.kind)
    {
        let mut names: Vec<&str> = item.trim_matches(['(', ')']).split(", ").collect();
        let Some(at) = names.iter().position(|one| one == from && once.contains(from)) else {
            return;
        };

        let name = if *mutable { format!("mut {name}") } else { name.clone() };
        names[at] = &name;
        *item = match names.as_slice() {
            [one] => (*one).to_owned(),
            all => format!("({})", all.join(", ")),
        };
        body.remove(0);
    }
}

/// The blocks that stand in a value.
fn inside(value: &mut Expr, once: &HashSet<String>) {
    if let Some(lines) = value.lines_mut() {
        block(lines, once);
    }
    value.all_parts_mut().into_iter().for_each(|part| inside(part, once));
}

/// Whether a line uses a name in one of its values, on every way through them.
fn finds(line: &StmtKind, name: &str) -> bool {
    line.values().into_iter().any(|value| find(value, name, &mut Vec::new()))
}

/// Goes to a name in a value, and notes what is worked out before it.
fn find<'a>(value: &'a Expr, name: &str, before: &mut Vec<&'a Expr>) -> bool {
    if matches!(value, Expr::Name(one) if one == name) {
        return true;
    }
    let Some(parts) = value.parts() else {
        before.push(value);
        return false;
    };

    let count = before.len();
    for part in parts {
        if find(part, name, before) {
            return true;
        }
    }
    before.truncate(count);
    before.push(value);
    false
}

/// Whether a value can stand where a line uses its name.
fn fits(line: &StmtKind, name: &str, value: &Expr) -> bool {
    let mut before = Vec::new();
    let all = line.values();
    let Some(at) = all.iter().position(|one| find(one, name, &mut before)) else { return false };

    // A value that nobody says the type of has to get it from the line.
    let is_typed = matches!(line, StmtKind::Let { ty: Some(_), .. } | StmtKind::Return(_));
    if !is_typed && is_empty(value) {
        return false;
    }

    let does = does(value);
    if does == Does::Nothing {
        return true;
    }
    let is_heard = does == Does::Acts || may_stop(value);

    let is_ready = before.iter().all(|one| match self::does(one) {
        // Whatever would stop later may not stop first.
        _ if is_heard && may_stop(one) => false,
        Does::Nothing => true,
        Does::Names => !changes_any(value, one),
        Does::Looks => does <= Does::Names,
        Does::Acts => false,
    });
    is_ready && !outlives(line, name) && (!holds(value) || lets_hold(line, all[at], name, value))
}

/// Whether a line leaves a name for something that may be inside of what only this line would have.
fn outlives(line: &StmtKind, name: &str) -> bool {
    let is_kept = match line {
        StmtKind::Let { ty, .. } => ty.as_ref().is_none_or(|ty| ty.contains('&')),
        StmtKind::Match { takes, .. } => takes.is_some(),
        StmtKind::LetSome { .. } | StmtKind::LetList { .. } => true,
        _ => false,
    };
    is_kept && line.values().into_iter().any(|value| is_lent(value, name))
}

/// Whether a value only borrows what has this name.
fn is_lent(value: &Expr, name: &str) -> bool {
    let is_it = |one: &Expr| find(one, name, &mut Vec::new());
    match value {
        Expr::Borrow(one) | Expr::BorrowMut(one) => is_it(one),
        Expr::Method { on, .. } if is_it(on) => true,
        Expr::Written(_) => is_it(value),
        _ => value.parts().into_iter().flatten().any(|part| is_lent(part, name)),
    }
}

/// Whether a line may keep open what a value looks into until the line is over.
fn lets_hold(line: &StmtKind, whole: &Expr, name: &str, value: &Expr) -> bool {
    let is_short = matches!(
        line,
        StmtKind::Let { .. }
            | StmtKind::Return(_)
            | StmtKind::Value(_)
            | StmtKind::Assign { .. }
            | StmtKind::If { .. }
            | StmtKind::While { .. }
    );

    // A name for what is looked into needs the thing to stay open.
    let is_reference =
        matches!(value, Expr::Borrow(_) | Expr::Help { helper: Helper::Item | Helper::Entry, .. });
    let limit = if changes(value) { Does::Names } else { Does::Looks };
    let others = line.values();
    let quiet = others.iter().all(|one| without(one, name) <= limit);
    is_short && !(is_reference && matches!(whole, Expr::Name(_))) && quiet
}

/// What a value does besides the part with this name.
fn without(value: &Expr, name: &str) -> Does {
    if matches!(value, Expr::Name(one) if one == name) {
        return Does::Nothing;
    }
    let Some(parts) = value.parts() else { return Does::Acts };
    let parts = parts.into_iter().map(|part| without(part, name)).max();
    parts.unwrap_or(Does::Nothing).max(itself(value))
}

/// Whether a value is empty in a way that says no type.
fn is_empty(value: &Expr) -> bool {
    match value {
        Expr::NoItems | Expr::NoEntries | Expr::NoMembers => true,
        Expr::Name(name) => name == "None",
        _ => false,
    }
}

/// Puts a value where its name stands.
fn put(line: &mut StmtKind, name: &str, value: Expr) {
    let mut value = Some(value);
    for one in line.values_mut() {
        replace(one, name, &mut value, false);
    }
}

/// The same in one value. A number behind a reference says that it is an int.
fn replace(of: &mut Expr, name: &str, value: &mut Option<Expr>, is_open: bool) {
    if matches!(of, Expr::Name(one) if one == name) {
        if let Some(value) = value.take() {
            *of = match value {
                Expr::Int(number) if is_open => Expr::Name(format!("{number}_i64")),
                value => value,
            };
        }
        return;
    }

    if value.is_none() {
        return;
    }

    let is_open = match of {
        Expr::Borrow(_) | Expr::Format { .. } | Expr::Written(_) => true,
        Expr::Help { helper, .. } => helper.takes_any(),
        _ => false,
    };
    of.all_parts_mut().into_iter().for_each(|part| replace(part, name, value, is_open));
}
