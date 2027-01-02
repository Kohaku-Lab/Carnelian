//! What a loop asks first, in its head.

use crate::form::inline::{holds, only_names, put_in, said_in};
use crate::form::rust::{Expr, Helper, Stmt, StmtKind};

/// Writes the loops in these lines with what they ask in their heads.
pub fn heads(lines: &mut Vec<Stmt>) {
    for line in lines.iter_mut() {
        line.kind.blocks_mut().into_iter().for_each(heads);
        line.kind.values_mut().into_iter().for_each(inside);
        asks(&mut line.kind);
    }
    (1..lines.len()).rev().for_each(|at| gives(lines, at));
    (1..lines.len()).rev().for_each(|at| opens(lines, at));
}

/// A walk from zero up to the length, where the only use of the number is to take the item.
pub(super) fn by_number(lines: &mut Vec<Stmt>, at: usize) -> bool {
    let StmtKind::For { label, pattern, source, body, .. } = &lines[at].kind else { return false };
    let Some(end) = end_of_range(source) else { return false };
    let (count, end) = match (&lines[at - 1].kind, end) {
        (StmtKind::Let { name, mutable: false, value: Some(len), .. }, Expr::Name(to))
            if name == to =>
        {
            (Some(name), len)
        }
        _ => (None, end),
    };
    let Expr::Written(len) = end else { return false };
    let [Ok(before), Err(Expr::Name(all)), Ok(behind)] = len.as_slice() else { return false };

    let Some((first, rest)) = body.split_first() else { return false };
    let StmtKind::Let { mutable: false, name: one, value: Some(found), .. } = &first.kind else {
        return false;
    };
    let (read, copied) = match found {
        Expr::Deref(value) => (&**value, true),
        expr => (expr, false),
    };
    let is_item = matches!(read, Expr::Help { helper: Helper::Item, args }
        if matches!(args.as_slice(), [Expr::Borrow(of), Expr::Name(number), _]
            if number == pattern && matches!(&**of, Expr::Name(of) if of == all)));

    let free = |line: &Stmt| !line.says(all) && !line.says(pattern);
    let uses_count = |line: &Stmt| count.is_some_and(|n| line.says(n));
    let used = rest.iter().chain(&lines[at + 1..]).any(uses_count);
    let known = !format!("{body:?}").contains("Rust");
    if !is_item
        || !known
        || used
        || !rest.iter().all(free)
        || before != "("
        || behind != ".len() as i64)"
    {
        return false;
    }

    let remove = count.is_some();
    let source = Expr::name(all).method("iter", vec![]);
    lines[at].kind = StmtKind::For {
        label: label.clone(),
        pattern: one.clone(),
        source: if copied { source.method("copied", vec![]) } else { source },
        is_slice: true,
        is_iterator: true,
        body: rest.to_vec(),
    };
    if remove {
        lines.remove(at - 1);
    }
    true
}

/// The exclusive end of a range that counts upwards from zero by ones.
fn end_of_range(source: &Expr) -> Option<&Expr> {
    let zero =
        |expr: &Expr| matches!(expr, Expr::Int(0)) || matches!(expr, Expr::Name(x) if x == "0_i64");
    let Expr::Written(parts) = source else { return None };
    match parts.as_slice() {
        [Ok(range), Err(from), Ok(_), Err(to), Ok(_), Err(Expr::Name(step)), Ok(_), Err(Expr::Line(_)), Ok(_)]
            if range == "crn::range(" && zero(from) && step == "1_i64" =>
        {
            Some(to)
        }
        [Err(from), Ok(dots), Err(to)] if zero(from) && dots == ".." => Some(to),
        _ => None,
    }
}

/// The loops in the lines of a value.
fn inside(value: &mut Expr) {
    if let Some(lines) = value.lines_mut() {
        heads(lines);
    }
    value.all_parts_mut().into_iter().for_each(inside);
}

/// `loop { let Some(one) = next else { break }; ... }` and `loop { if !on { break } ... }` with a `while`.
fn asks(line: &mut StmtKind) {
    let StmtKind::While { label, condition: condition @ None, body } = line else { return };
    let is_end = |lines: &[Stmt]| is_end(label.as_deref(), lines);

    let asked = match body.first().map(|line| &line.kind) {
        // What it looks into would stay open for the whole round.
        Some(StmtKind::LetSome { name, value, otherwise })
            if is_end(otherwise) && !holds(value) =>
        {
            Expr::IsSome { name: name.clone(), value: Box::new(value.clone()) }
        }

        Some(StmtKind::If { condition, body, otherwise })
            if is_end(body) && otherwise.is_empty() =>
        {
            match condition {
                Expr::Not(one) => (**one).clone(),
                one => Expr::Not(Box::new(one.clone())),
            }
        }
        _ => return,
    };

    body.remove(0);
    *condition = Some(asked);
}

/// Whether these lines only go behind the loop with this label.
pub fn is_end(label: Option<&str>, lines: &[Stmt]) -> bool {
    match lines {
        [Stmt { kind: StmtKind::Break, .. }] => true,
        [Stmt { kind: StmtKind::Value(Expr::Leave { label: to, value: None, .. }), .. }] => {
            label == Some(to)
        }
        _ => false,
    }
}

/// `let mut walk = all; while let Some(one) = walk.next() { ... }` with a `for`.
fn gives(lines: &mut Vec<Stmt>, at: usize) {
    // What stays open for the whole loop may stand between the two.
    let opens = lines[..at].iter().rev().take_while(|line| is_opening(&line.kind)).count();

    let counter = matches!(
        lines[at - 1].kind,
        StmtKind::Let { mutable: true, value: Some(Expr::Int(_)), .. }
    );
    let Some(from) = at.checked_sub(opens + 1 + usize::from(counter)) else { return };

    let StmtKind::Let { mutable: true, name, value: Some(all), .. } = &lines[from].kind else {
        return;
    };
    if opens > 0 && !only_names(all) {
        return;
    }

    let StmtKind::While { label, condition: Some(Expr::IsSome { name: one, value }), body } =
        &lines[at].kind
    else {
        return;
    };

    let is_walk = |one: &Expr| match one {
        Expr::BorrowMut(one) => matches!(&**one, Expr::Name(walk) if walk == name),
        one => matches!(one, Expr::Name(walk) if walk == name),
    };

    let is_next = match &**value {
        Expr::Method { on, name, args } => name == "next" && args.is_empty() && is_walk(on),
        Expr::Written(parts) => {
            matches!(parts.as_slice(), [Err(on), Ok(next)] if next == ".next()" && is_walk(on))
        }
        _ => false,
    };
    let is_said =
        body.iter().chain(&lines[from + 1..at]).chain(&lines[at + 1..]).any(|line| line.says(name));
    if !is_next || is_said || holds(all) {
        return;
    }

    let kind = StmtKind::For {
        label: label.clone(),
        pattern: one.clone(),
        source: all.clone(),
        is_slice: false,
        is_iterator: true,
        body: body.clone(),
    };
    lines[at].kind = kind;
    lines.remove(from);
}

/// `let all_ = all.borrow(); for one in all_.iter() { ... } drop(all_);` in one line, where only the head of the
/// loop looks into it.
fn opens(lines: &mut Vec<Stmt>, at: usize) {
    let Some([before, line, rest @ ..]) = lines.get(at - 1..) else { return };
    let StmtKind::Let { name, value: Some(all), .. } = &before.kind else { return };
    let StmtKind::For { source, body, .. } = &line.kind else { return };
    if !is_opening(&before.kind) || said_in(source).get(name) != Some(&1) {
        return;
    }

    let is_drop = |line: &Stmt| {
        matches!(&line.kind, StmtKind::Value(Expr::Call { function, args })
            if function == "drop" && matches!(args.as_slice(), [Expr::Name(one)] if one == name))
    };
    let closes = rest.first().is_some_and(is_drop);
    if body.iter().chain(&rest[usize::from(closes)..]).any(|line| line.says(name)) {
        return;
    }

    let (name, all) = (name.clone(), all.clone());
    if closes {
        lines.remove(at + 1);
    }
    if let StmtKind::For { source, .. } = &mut lines[at].kind {
        put_in(source, &name, all);
    }
    lines.remove(at - 1);
}

/// Whether a line only opens something to look at: `let team_ = team.borrow();`.
fn is_opening(line: &StmtKind) -> bool {
    let StmtKind::Let { mutable: false, value: Some(Expr::Method { on, name, args }), .. } = line
    else {
        return false;
    };
    name == "borrow" && args.is_empty() && matches!(&**on, Expr::Name(_))
}

/// Whether a value gives one item after the other by itself.
pub(super) fn gives_items(source: &Expr) -> bool {
    match source {
        Expr::Method { name, .. } => {
            matches!(
                name.as_str(),
                "iter" | "keys" | "copied" | "cloned" | "map" | "chars" | "zip" | "filter"
            )
        }
        Expr::Range { to, .. } => to.is_some(),
        Expr::Written(parts) => {
            matches!(parts.first(), Some(Ok(text)) if text.starts_with("crn::range("))
                || matches!(parts.as_slice(), [Err(_), Ok(dots), Err(_)] if dots == "..")
                || matches!(parts.as_slice(), [Ok(a), Err(_), Ok(dots), Err(_), Ok(b)]
                    if a == "(" && dots == ".." && b == ")")
        }
        _ => false,
    }
}
