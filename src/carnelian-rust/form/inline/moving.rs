//! Which values go to where they are used.

use std::collections::{HashMap, HashSet};

use crate::form::inline::does::{
    changes, changes_any, does, gives_away, holds, itself, may_stop, Does,
};
use crate::form::inline::said::{count_value, said_once};
use crate::form::plain::Places;
use crate::form::rust::{Expr, Helper, Stmt, StmtKind};

/// Puts values where they are used, in the lines of a function. `temporary` are the names that no program says.
pub fn inline(lines: &mut Vec<Stmt>, temporary: &HashSet<String>, places: Places) {
    let once = said_once(lines, temporary);
    block(lines, &once, places);
}

/// The lines of one block, from the last to the first, so that what is put into a line can go on with it.
fn block(lines: &mut Vec<Stmt>, once: &HashSet<String>, places: Places) {
    for line in lines.iter_mut() {
        line.kind.blocks_mut().into_iter().for_each(|below| block(below, once, places));
        line.kind.values_mut().into_iter().for_each(|value| inside(value, once, places));
    }

    let mut at = lines.len();
    while at > 0 {
        at -= 1;
        let StmtKind::Let { mutable: false, name, value: Some(value), ty } = &lines[at].kind else {
            continue;
        };
        // One of several classes becomes `dyn` only by the type that is said here.
        let is_turned = ty.as_ref().is_some_and(|ty| ty.contains("dyn "));
        if is_turned || !once.contains(name) {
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

        if !places.same_line(lines[at].span, lines[user].span)
            && (does(value) == Does::Acts || may_stop(value))
        {
            continue;
        }
        let taken = lines.remove(at);
        if let StmtKind::Let { name, value: Some(value), .. } = taken.kind {
            put(&mut lines[user - 1].kind, &name, value);
        }
    }
}

/// The blocks that stand in a value.
fn inside(value: &mut Expr, once: &HashSet<String>, places: Places) {
    value.change_lines(|lines| block(lines, once, places));
    value.all_parts_mut().into_iter().for_each(|part| inside(part, once, places));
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

    // What a loop goes through stays as it is, also when a name in it gets another value.
    if let StmtKind::For { body, .. } = line {
        if gets_another(body, value) {
            return false;
        }
    }

    // A value that nobody says the type of has to get it from the line.
    let is_whole = matches!(all[at], Expr::Name(_));
    let is_typed =
        is_whole && matches!(line, StmtKind::Let { ty: Some(_), .. } | StmtKind::Return(_));
    if !is_typed && asks_for_type(value) {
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
        // What went away there is not here any more.
        _ if gives_away(one, value) => false,
        Does::Nothing => true,
        Does::Names => !changes_any(value, one),
        Does::Looks => does <= Does::Names,
        Does::Acts => false,
    });
    is_ready && !outlives(line, name) && (!holds(value) || lets_hold(line, all[at], name, value))
}

/// Whether one of these lines gives another value to a variable that is named in `value`.
fn gets_another(lines: &[Stmt], value: &Expr) -> bool {
    let mut names = HashMap::new();
    count_value(value, &mut names);

    // What stands in the lines of a value counts, too.
    let text = format!("{lines:?}");
    names.keys().any(|name| text.contains(&format!("Assign {{ place: Name({name:?})")))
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
    // A name cannot get another value while its old one is open.
    if let StmtKind::Assign { place: Expr::Name(place), .. } = line {
        let mut names = HashMap::new();
        count_value(value, &mut names);
        if names.contains_key(place) {
            return false;
        }
    }

    // What is open could lead into the very variable that gets something else here.
    if matches!(line, StmtKind::Assign { place: Expr::Name(_), .. }) {
        return false;
    }

    // A pattern in a head keeps open what it looks into for as long as the block runs.
    let is_pattern = |one: &Expr| matches!(one, Expr::IsLet { .. } | Expr::IsSome { .. });
    if line.values().into_iter().any(is_pattern) {
        return false;
    }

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

/// Whether a value says no type: it is empty, or could be collected into anything.
fn asks_for_type(value: &Expr) -> bool {
    match value {
        Expr::Method { name, .. } => name == "collect",
        Expr::NoItems | Expr::NoEntries | Expr::NoMembers => true,
        Expr::Name(name) => name == "None",
        _ => false,
    }
}

/// Puts a value where its name stands in another one.
pub fn put_in(of: &mut Expr, name: &str, value: Expr) {
    replace(of, name, &mut Some(value), At::Known);
}

/// The same in a line.
fn put(line: &mut StmtKind, name: &str, value: Expr) {
    let mut value = Some(value);
    for one in line.values_mut() {
        replace(one, name, &mut value, At::Known);
    }
}

/// Where a value stands, as far as a number has to say its type there.
#[derive(Clone, Copy, PartialEq, Eq)]
enum At {
    Known,
    /// Behind a reference, where any type would do.
    Open,
    /// In front of the name of a method.
    Receiver,
}

/// The same in one value.
fn replace(of: &mut Expr, name: &str, value: &mut Option<Expr>, at: At) {
    if matches!(of, Expr::Name(one) if one == name) {
        if let Some(value) = value.take() {
            *of = typed(value, at);
        }
        return;
    }
    if value.is_none() {
        return;
    }

    match of {
        Expr::Written(parts) => {
            for one in 0..parts.len() {
                let behind = parts.get(one + 1).and_then(|part| part.as_ref().ok());
                let is_receiver = behind.is_some_and(|text| text.starts_with('.'));
                if let Err(part) = &mut parts[one] {
                    replace(part, name, value, if is_receiver { At::Receiver } else { At::Open });
                }
            }
        }

        Expr::Method { on, args, .. } => {
            replace(on, name, value, At::Receiver);
            args.iter_mut().for_each(|part| replace(part, name, value, At::Known));
        }

        _ => {
            let at = match of {
                Expr::Borrow(_) | Expr::Format { .. } | Expr::Cast { .. } | Expr::As { .. } => {
                    At::Open
                }
                Expr::Call { .. } => At::Open,
                Expr::Help { helper, .. } if helper.takes_any() => At::Open,
                _ => At::Known,
            };
            of.all_parts_mut().into_iter().for_each(|part| replace(part, name, value, at));
        }
    }
}

/// A number with its type, where nothing around it says that.
fn typed(value: Expr, at: At) -> Expr {
    let text = match value {
        Expr::Int(number) if at != At::Known || i32::try_from(number).is_err() => {
            format!("{number}_i64")
        }
        Expr::Float(number) if at != At::Known && number.is_finite() => format!("{number:?}_f64"),
        value => return value,
    };
    let is_split = at == At::Receiver && text.starts_with('-');
    Expr::Name(if is_split { format!("({text})") } else { text })
}
