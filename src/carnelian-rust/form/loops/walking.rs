//! Loops through something that may fail at each item, and loops that number their items.

use crate::form::inline::said_in;
use crate::form::loops::heads::is_end;
use crate::form::loops::steps::small_start;
use crate::form::rust::{Expr, Stmt, StmtKind};

/// Writes such loops in these lines with a `for`.
pub fn walking(lines: &mut Vec<Stmt>) {
    for line in lines.iter_mut() {
        line.kind.blocks_mut().into_iter().for_each(walking);
        line.kind.values_mut().into_iter().for_each(inside);
        lone_loop(&mut line.kind);
        byte_walk(&mut line.kind);
    }

    let mut at = 1;
    while at < lines.len() {
        // One line in front is gone then.
        match iterator(lines, at) || numbered(lines, at) {
            true => at = (at - 1).max(1),
            false => at += 1,
        }
    }
}

/// Lists used only for testing membership or walking their items once.
pub fn once(value: &mut Expr) {
    let Expr::Method { name, on, .. } = value else { return };
    if !matches!(name.as_str(), "contains" | "iter") {
        return;
    }
    let base = if let Expr::Borrow(inner) = &mut **on { inner } else { on };
    if let Expr::Items(items) = &mut **base {
        if items.len() <= 32 && !items.is_empty() {
            **base = Expr::Array(std::mem::take(items));
        }
    }
}

/// The bytes of text that stays unchanged, converted to integers one at a time.
fn byte_walk(line: &mut StmtKind) {
    use crate::form::loops::gathering::method;

    let StmtKind::For { source, body, .. } = line else { return };
    let input = method(source, "copied").and_then(|x| method(x, "iter"));
    let Some(Expr::Written(parts)) = input else { return };
    let [Err(Expr::Written(bytes)), Ok(made)] = parts.as_slice() else { return };
    let [Err(text), Ok(encoded)] = bytes.as_slice() else { return };

    if made != ".iter().map(|&b| i64::from(b)).collect::<Vec<_>>()"
        || encoded != ".as_bytes().to_vec()"
    {
        return;
    }
    match text {
        Expr::Name(name) if !body.iter().any(|line| line.says(name)) => (),
        Expr::Text(_) => (),
        _ => return,
    }

    *source = text.clone().method("bytes", vec![]).method("map", vec![Expr::name("i64::from")]);
}

/// The loops in the lines of a value.
fn inside(value: &mut Expr) {
    value.change_lines(walking);
    value.all_parts_mut().into_iter().for_each(inside);
}

/// A block whose first and only task is to run a loop.
fn lone_loop(kind: &mut StmtKind) {
    let StmtKind::Value(Expr::Labelled { label, body, end: None }) = kind else { return };
    let [walk, end] = body.as_slice() else { return };
    let leaves =
        matches!(&end.kind, StmtKind::Value(Expr::Leave { label: to, value: None }) if label == to);
    if leaves && matches!(walk.kind, StmtKind::For { .. }) && !walk.leaves(label) {
        *kind = walk.kind.clone();
    }
}

/// A walk that asks for the next item until there is none, with or without an error.
fn iterator(lines: &mut Vec<Stmt>, at: usize) -> bool {
    let StmtKind::While { label, condition: None, body } = &lines[at].kind else { return false };
    let [first, second, rest @ ..] = body.as_slice() else { return false };

    let StmtKind::Let { mutable: false, name: next, value: Some(asked), .. } = &first.kind else {
        return false;
    };
    let Some((walk, asks)) = walk_of(asked, next) else { return false };
    let StmtKind::LetSome { name: one, value, otherwise } = &second.kind else { return false };
    let is_it = |value: &Expr| matches!(value, Expr::Name(name) if name == next);
    let is_borrowed = matches!(value, Expr::Borrow(inner) if is_it(inner));
    if !(is_borrowed || is_it(value)) || !is_end(label.as_deref(), otherwise) {
        return false;
    }

    // Only lines that do nothing may stand between the walk and its loop.
    let begins = lines[..at]
        .iter()
        .rposition(|line| matches!(&line.kind, StmtKind::Let { name, .. } if name == walk));
    let Some(begins) = begins else { return false };
    let is_still = |line: &Stmt| {
        matches!(&line.kind, StmtKind::Let { value: Some(Expr::Int(_) | Expr::Unit), .. })
    };
    let StmtKind::Let { value: Some(all), .. } = &lines[begins].kind else { return false };

    // What the walk goes through stays borrowed until the loop is over.
    let is_free = |line: &Stmt| !line.says(walk) && !line.says(next);
    let tail = &lines[at + 1..];
    let is_over = match asked {
        Expr::Try(_) => {
            tail.iter().all(|line| !line.says(walk))
                && !rest.iter().any(|line| said_in(all).keys().any(|name| line.says(name)))
        }
        _ => ends_here(tail),
    };

    if !lines[begins + 1..at].iter().all(is_still) || !rest.iter().all(is_free) || !is_over {
        return false;
    }

    let value = if is_borrowed { asks.borrow() } else { asks };
    let mut inner = second.clone();
    inner.kind = StmtKind::Let { mutable: false, name: one.clone(), ty: None, value: Some(value) };

    let body = std::iter::once(inner).chain(rest.iter().cloned()).collect();
    let (label, pattern, source) = (label.clone(), next.clone(), all.clone());
    lines[at].kind =
        StmtKind::For { label, pattern, source, is_slice: false, is_iterator: false, body };
    lines.remove(begins);
    true
}

/// Whether an iterator would be dropped immediately after its loop.
fn ends_here(tail: &[Stmt]) -> bool {
    matches!(tail, [] | [Stmt { kind: StmtKind::Value(Expr::Leave { value: None, .. }), .. }])
}

/// The iterator and the conversion still needed for each item.
fn walk_of<'a>(asked: &'a Expr, next: &str) -> Option<(&'a str, Expr)> {
    use crate::form::loops::gathering::{method, named};

    let item = Expr::name(next);
    let (ask, value) = match asked {
        Expr::Try(result) => (method(result, "transpose")?, Expr::Try(Box::new(item))),
        Expr::Method { name, on, args } if name == "map" => {
            let [Expr::Closure { params, value }] = args.as_slice() else { return None };
            let [one] = params.as_slice() else { return None };

            if !named(method(value, "to_owned")?, one) {
                return None;
            }
            (&**on, item.method("to_owned", vec![]))
        }
        other => (other, item),
    };

    let receiver = method(ask, "next")?;
    let walk = if let Expr::BorrowMut(inner) = receiver { inner } else { receiver };
    let Expr::Name(name) = walk else { return None };
    Some((name, value))
}

/// `let mut count = 1; for one in all { let number = count; count += 1; ... }` with the numbers in the head.
fn numbered(lines: &mut Vec<Stmt>, at: usize) -> bool {
    let StmtKind::Let { mutable: true, name: count, value: Some(Expr::Int(from)), .. } =
        &lines[at - 1].kind
    else {
        return false;
    };
    let StmtKind::For { label, pattern, source, body, .. } = &lines[at].kind else { return false };

    // Before the number only names are given, so every round counts.
    let is_let = |line: &&Stmt| matches!(line.kind, StmtKind::Let { .. });
    let names = body.iter().take_while(is_let).count();
    let takes = body[..names].iter().position(|line| {
        matches!(&line.kind, StmtKind::Let { value: Some(Expr::Name(one)), .. } if one == count)
    });

    let Some(takes) = takes else { return false };

    let is_counted = body.get(takes + 1).is_some_and(|line| counts(&line.kind, count));
    let StmtKind::Let { mutable: false, name: number, .. } = &body[takes].kind else {
        return false;
    };

    let mut rest = body.clone();
    rest.drain(takes..(takes + 2).min(body.len()));

    let number = named_part(&mut rest, takes, number);
    let pattern = named_part(&mut rest, 0, pattern);

    let mut others = rest.iter().chain(&lines[at + 1..]);
    if !is_counted || !small_start(*from) || others.any(|line| line.says(count)) {
        return false;
    }

    let numbers = Expr::Name(format!("({from}_i64..)"));
    lines[at].kind = StmtKind::For {
        label: label.clone(),
        pattern: format!("({number}, {pattern})"),
        source: numbers.method("zip", vec![source.clone()]),
        is_slice: false,
        is_iterator: true,
        body: rest,
    };
    lines.remove(at - 1);
    true
}

/// The name a loop gives to a number or item before its first use.
fn named_part(lines: &mut Vec<Stmt>, at: usize, part: &str) -> String {
    if let Some(StmtKind::Let { mutable: false, name, value: Some(Expr::Name(from)), .. }) =
        lines.get(at).map(|line| &line.kind)
    {
        if from == part && !lines[at + 1..].iter().any(|line| line.says(from)) {
            let name = name.clone();
            lines.remove(at);
            return name;
        }
    }
    part.to_owned()
}

/// Whether a line adds one to a number.
fn counts(line: &StmtKind, count: &str) -> bool {
    let StmtKind::Assign { place: Expr::Name(place), value: Expr::Written(parts) } = line else {
        return false;
    };
    let is_it = |part: &Expr, text: &str| matches!(part, Expr::Name(name) if name == text);

    match parts.as_slice() {
        [Ok(before), Err(left), Ok(sign), Err(right), Ok(at), Err(Expr::Line(_)), Ok(_)] => {
            let is_sum = before == "(crn::int(" && sign == ") + " && at == ").at(";
            is_sum && place == count && is_it(left, count) && is_it(right, "1_i64")
        }
        _ => false,
    }
}
