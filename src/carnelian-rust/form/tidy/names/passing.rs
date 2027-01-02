//! Names that are there for a while only: another name for a thing, and what is opened for a single line.

use std::collections::HashSet;

use crate::form::inline::{does, holds, may_stop, put_in, stays_changing, Does};
use crate::form::plain::Places;
use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::form::tidy::going::{each_block, given, rename, times};

/// Leaves out such names in the lines of a function. `temporary` are the names that no program says.
pub fn names(lines: &mut Vec<Stmt>, temporary: &HashSet<String>, places: Places) {
    let own = given(lines);
    each_block(lines, &mut |lines| {
        let mut at = 0;
        while at < lines.len() {
            let is_less = takes_over(lines, at, temporary)
                || opened_once(lines, at)
                || ends_with(lines, at, temporary, (&own, places));
            // What stood before may fit now, too.
            at = if is_less { at.saturating_sub(2) } else { at + 1 };
        }
    });
}

/// `let found = made;` where `made` was only there to get its value: it is `found` from the start.
fn takes_over(lines: &mut Vec<Stmt>, at: usize, temporary: &HashSet<String>) -> bool {
    let StmtKind::Let { mutable, name, ty, value: Some(Expr::Name(from)) } = &lines[at].kind else {
        return false;
    };
    let (mutable, name, ty, from) = (*mutable, name.clone(), ty.clone(), from.clone());
    if !temporary.contains(&from) || name == from {
        return false;
    }

    let begins = lines[..at]
        .iter()
        .rposition(|line| matches!(&line.kind, StmtKind::Let { name, .. } if *name == from));
    let Some(begins) = begins else { return false };
    let StmtKind::Let { ty: first, mutable: was_mutable, .. } = &lines[begins].kind else {
        return false;
    };

    // The same type, nobody who asks for the old name, and no other thing that has the new one.
    let is_same = ty.is_none() || first.is_none() || *first == ty;
    let is_free = times(&lines[at + 1..], &from) == 0 && times(&lines[begins..at], &name) == 0;
    if !is_same || !is_free || (mutable && !was_mutable && is_looked_at(&lines[begins..at], &from))
    {
        return false;
    }

    let ty = first.clone().or(ty);
    lines.remove(at);
    rename(&mut lines[begins + 1..at], &from, &name);
    if let StmtKind::Let { mutable: kept, ty: known, name: bound, .. } = &mut lines[begins].kind {
        *bound = name;
        *kept |= mutable;
        *known = ty;
    }
    true
}

/// Whether other names may look into a variable, so that it cannot change.
fn is_looked_at(lines: &[Stmt], name: &str) -> bool {
    times(&lines[1..], name) > 0
}

/// `let one_ = one.borrow(); use(one_); drop(one_);` in one line.
fn opened_once(lines: &mut Vec<Stmt>, at: usize) -> bool {
    let Some([first, line, last, ..]) = lines.get(at..) else { return false };
    let StmtKind::Let { mutable: false, name, value: Some(value), .. } = &first.kind else {
        return false;
    };

    let is_drop = matches!(&last.kind, StmtKind::Value(Expr::Call { function, args })
        if matches!(function.as_str(), "drop" | "std::mem::drop")
            && matches!(args.as_slice(), [Expr::Name(one)] if one == name));

    if !is_drop || !is_opening(value) || times(std::slice::from_ref(line), name) != 1 {
        return false;
    }

    // What the line gives may not lead into what is closed behind it.
    let used = match &line.kind {
        StmtKind::Let { ty: Some(ty), value: Some(used), .. }
            if !ty.contains(['&', '\'']) && !ty.contains("dyn ") =>
        {
            used
        }
        StmtKind::Value(used) => used,
        _ => return false,
    };

    if !is_first(used, name) {
        return false;
    }

    let (name, value) = (name.clone(), value.clone());
    lines[at + 1].kind.values_mut().into_iter().for_each(|one| {
        put_in(one, &name, value.clone());
    });
    lines.remove(at + 2);
    lines.remove(at);
    true
}

/// `let one = value; one` at the end of a function, and the same where the end looks into `one`. Several that
/// only open something, each for the next, go there together.
fn ends_with(
    lines: &mut Vec<Stmt>,
    at: usize,
    temporary: &HashSet<String>,
    (own, places): (&HashSet<String>, Places),
) -> bool {
    let count = lines.len() - at - 1;
    let opens = |line: &Stmt| match &line.kind {
        StmtKind::Let { mutable: false, value: Some(value), .. } => is_opening(value),
        _ => false,
    };
    if count == 0 || !lines[at + 1..lines.len() - 1].iter().all(opens) {
        return false;
    }

    let mut tried = lines[at..].to_vec();
    while tried.len() > 1 {
        if !joins_end(&mut tried, temporary, places) {
            return false;
        }
    }
    let kept: HashSet<String> = given(&mut lines[..at].to_vec());
    let is_own = |name: &String| own.contains(name) && kept.contains(name);
    let own: HashSet<String> = own.iter().filter(|name| is_own(name)).cloned().collect();
    if tried[0].kind.values().into_iter().any(|value| opens_own(value, &own)) {
        return false;
    }

    lines.splice(at.., tried);
    true
}

/// Puts the value of the line before the last one into that.
fn joins_end(lines: &mut Vec<Stmt>, temporary: &HashSet<String>, places: Places) -> bool {
    let at = lines.len() - 2;
    let StmtKind::Let { name, ty, value: Some(value), .. } = &lines[at].kind else { return false };
    let (StmtKind::Last(used) | StmtKind::Return(Some(used))) = &lines[at + 1].kind else {
        return false;
    };

    // A stop says the line that it was called on.
    let is_heard = does(value) == Does::Acts || may_stop(value);
    if is_heard && !places.same_line(lines[at].span, lines[at + 1].span) {
        return false;
    }
    let is_opened = is_opening(value);
    if !(is_opened || temporary.contains(name)) || times(&lines[at + 1..], name) != 1 {
        return false;
    }

    // The head of a function says the type of what it returns.
    let is_known = is_opened || ty.as_ref().is_some_and(|ty| is_small(ty));
    let is_whole = matches!(used, Expr::Name(_));
    let is_said = is_whole && matches!(lines[at + 1].kind, StmtKind::Return(_));
    if !(is_known || is_said) || !is_first(used, name) {
        return false;
    }
    if stays_changing(&lines[at + 1].kind, name, value) {
        return false;
    }

    let (name, value) = (name.clone(), value.clone());
    lines[at + 1].kind.values_mut().into_iter().for_each(|one| {
        put_in(one, &name, value.clone());
    });
    lines.remove(at);
    true
}

/// Whether nothing has to say that a value is of this type.
fn is_small(ty: &str) -> bool {
    matches!(ty, "i64" | "f64" | "bool" | "String")
}

/// Whether a value is only something that is opened to look at it.
fn is_opening(value: &Expr) -> bool {
    let Expr::Method { on, name, args } = value else { return false };
    let mut of = &**on;
    while let Expr::Field { of: inner, .. } | Expr::Borrow(inner) = of {
        of = inner;
    }
    name == "borrow" && args.is_empty() && matches!(of, Expr::Name(_))
}

/// Whether a value asks for this name before it does anything else.
fn is_first(value: &Expr, name: &str) -> bool {
    match value {
        Expr::Name(one) => one == name,
        // What stands before it in a template or a call is worked out first.
        _ => value
            .parts()
            .and_then(|parts| {
                parts.into_iter().find(|part| !matches!(part, Expr::Line(_) | Expr::Text(_)))
            })
            .is_some_and(|part| is_first(part, name)),
    }
}

/// Whether a value keeps open something that belongs to a variable of the function. At the end of a block it
/// would last longer than that.
pub fn opens_own(value: &Expr, own: &HashSet<String>) -> bool {
    match value {
        // What a function opens it closes itself.
        Expr::Closure { .. } | Expr::Function { .. } | Expr::Stored { .. } => false,

        Expr::Method { on, name, .. }
            if matches!(name.as_str(), "borrow" | "borrow_mut" | "read_cell" | "write_cell") =>
        {
            times_in(on, own) || opens_own(on, own)
        }

        Expr::Choose { condition, yes, no } => {
            [condition, yes, no].into_iter().any(|one| opens_own(one, own))
        }

        // The lines of a block are over before its end.
        Expr::Block { value, .. } => opens_own(value, own),

        Expr::Written(parts) => {
            let is_open = parts.iter().flatten().any(|text| text.contains("borrow"));
            let mut values = parts.iter().filter_map(|part| part.as_ref().err());
            is_open || values.any(|one| opens_own(one, own))
        }
        _ => match value.parts() {
            Some(parts) => parts.into_iter().any(|part| opens_own(part, own)),
            None => holds(value),
        },
    }
}

/// Whether a value says one of these names.
fn times_in(value: &Expr, own: &HashSet<String>) -> bool {
    let text = format!("{value:?}");
    let is_word = |one: char| !one.is_alphanumeric() && one != '_';
    text.split(is_word).any(|word| own.contains(word))
}
