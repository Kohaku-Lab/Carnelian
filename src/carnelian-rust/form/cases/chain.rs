//! Blocks that each ask first, and leave for the next one where the answer is no.

use crate::form::cases::arms::arms;
use crate::form::cases::literals::Groups;
use crate::form::inline::holds;
use crate::form::rust::{Expr, Sign, Stmt, StmtKind};
use crate::program::Logic;
use crate::source::Span;

/// A case: what it asks, and what it does then.
struct Case {
    condition: Expr,
    body: Vec<Stmt>,
    span: Span,
}

/// Writes the cases in these lines with `if` and `match`.
pub fn cases(lines: &mut Vec<Stmt>, source: &[crate::program::Stmt]) {
    let mut groups = Groups::default();
    groups.collect(source);
    in_block(lines, &groups);
}

/// A literal match has to be recognized before its alternatives become separate `if` blocks.
fn in_block(lines: &mut Vec<Stmt>, groups: &Groups) {
    terminal(lines);
    let mut at = 0;
    while at < lines.len() {
        groups.replace(lines, at);
        lines[at].kind.values_mut().into_iter().for_each(|part| inside(part, groups));
        lines[at].kind.blocks_mut().into_iter().for_each(|body| in_block(body, groups));

        let StmtKind::Value(Expr::Labelled { label, body, end: None }) = &lines[at].kind else {
            at += 1;
            continue;
        };
        let Some(chain) = chain(label, body) else {
            at += 1;
            continue;
        };

        // Somebody further in may still go behind all cases.
        let is_said = chain.iter().any(|line| line.leaves(label));
        let count = chain.len();

        if !is_said && count == 1 {
            lines.splice(at..=at, chain);
        } else if is_said {
            let label = label.clone();
            lines[at].kind = StmtKind::Value(Expr::Labelled { label, body: chain, end: None });
        } else {
            lines[at].kind = StmtKind::Value(Expr::block(chain, Expr::Unit));
        }
        at += 1;
    }
}

/// An exhaustive case where every arm returns has no outer label.
fn terminal(lines: &mut Vec<Stmt>) {
    let Some((end, before)) = lines.split_last() else { return };
    if !matches!(&end.kind, StmtKind::Value(Expr::Name(name)) if name == "unreachable!()") {
        return;
    }
    let labelled =
        |line: &&Stmt| matches!(line.kind, StmtKind::Value(Expr::Labelled { end: None, .. }));
    let count = before.iter().rev().take_while(labelled).count();
    let from = before.len() - count;
    if count < 2 {
        return;
    }

    let Some(whole) = chain("", &lines[from..]) else { return };
    let [Stmt { kind: StmtKind::Match { arms, .. }, .. }] = whole.as_slice() else { return };
    let returns = |arm: &crate::form::rust::Arm| {
        matches!(arm.body.last().map(|one| &one.kind), Some(StmtKind::Return(_)))
    };
    if arms.iter().all(returns) {
        lines.splice(from.., whole);
    }
}

/// The cases in the lines of a value.
fn inside(value: &mut Expr, groups: &Groups) {
    if let Some(lines) = value.lines_mut() {
        in_block(lines, groups);
    }
    value.all_parts_mut().into_iter().for_each(|part| inside(part, groups));
}

/// The lines of a block with the label `out`, with its cases as one line.
pub(super) fn chain(out: &str, lines: &[Stmt]) -> Option<Vec<Stmt>> {
    let is_block = |line: &Stmt| matches!(&line.kind, StmtKind::Value(Expr::Labelled { end: None, label, .. }) if label != out);
    let from = lines.iter().position(is_block)?;
    let count = lines[from..].iter().take_while(|line| is_block(line)).count();
    let found: Option<Vec<Case>> =
        lines[from..from + count].iter().map(|line| case(out, line)).collect();

    // What stands behind the last case is for whatever none of them took.
    let mut rest = lines[from + count..].to_vec();
    drop_leave(out, &mut rest);
    for one in found?.into_iter().rev() {
        let kind = StmtKind::If { condition: one.condition, body: one.body, otherwise: rest };
        rest = vec![Stmt { kind, span: one.span }];
    }

    rest.iter_mut().for_each(arms);
    let mut all = lines[..from].to_vec();
    all.extend(rest);
    Some(all)
}

/// One block as a case of the block with the label `out`.
fn case(out: &str, line: &Stmt) -> Option<Case> {
    let StmtKind::Value(Expr::Labelled { label, body, .. }) = &line.kind else { return None };

    let mut asked: Vec<Expr> = Vec::new();
    let mut names = Vec::new();
    let mut rest = body.as_slice();
    while let Some((first, behind)) = rest.split_first() {
        let Some((condition, lets)) = question(label, first) else { break };

        // A pattern with names stands alone, or Rust would not know them in the next question.
        let is_pattern = matches!(condition, Expr::IsLet { .. } | Expr::IsSome { .. });
        if is_pattern && !asked.is_empty() {
            break;
        }
        asked.push(condition);
        names = lets;
        rest = behind;
        if is_pattern {
            break;
        }
    }

    let mut body: Vec<Stmt> = names.into_iter().chain(rest.iter().cloned()).collect();
    let is_over = goes_away(&body);
    drop_leave(out, &mut body);
    if asked.is_empty() || !is_over || body.iter().any(|line| line.leaves(label)) {
        return None;
    }

    let all = |left: Expr, right: Expr| Expr::Binary {
        sign: Sign::Logic(Logic::And),
        left: Box::new(left),
        right: Box::new(right),
    };
    Some(Case { condition: asked.into_iter().reduce(all)?, body, span: line.span })
}

/// What a line asks that leaves the block with this label where the answer is no, and the lines that give names
/// to what was found.
fn question(label: &str, line: &Stmt) -> Option<(Expr, Vec<Stmt>)> {
    let leaves = |lines: &[Stmt]| matches!(lines, [one] if is_leave(label, one));

    match &line.kind {
        StmtKind::If { condition, body, otherwise } if otherwise.is_empty() && leaves(body) => {
            let condition = match condition {
                Expr::Not(one) => (**one).clone(),
                one => Expr::Not(Box::new(one.clone())),
            };
            Some((condition, Vec::new()))
        }

        // What a pattern in a head looks into would stay open for all of the case.
        StmtKind::LetSome { value, .. } | StmtKind::Match { subject: value, .. }
            if holds(value) =>
        {
            None
        }

        StmtKind::LetSome { name, value, otherwise } if leaves(otherwise) => {
            let value = Box::new(value.clone());
            Some((Expr::IsSome { name: name.clone(), value }, Vec::new()))
        }

        StmtKind::Match { takes: Some(takes), subject, arms, .. } => {
            let [found, other] = arms.as_slice() else { return None };
            let is_whole = found.guard.is_none() && other.guard.is_none() && other.pattern == "_";
            let [Stmt { kind: StmtKind::Last(value), .. }] = found.body.as_slice() else {
                return None;
            };
            if !is_whole || !leaves(&other.body) {
                return None;
            }

            let (pattern, lets) = named(takes, &found.pattern, value, line.span)?;
            Some((Expr::IsLet { pattern, value: Box::new(subject.clone()) }, lets))
        }
        _ => None,
    }
}

/// A pattern that gives the names of `takes`, which is `let name = ` or `let (one, other) = `, and lines for
/// those that need more than a name in it.
fn named(takes: &str, pattern: &str, value: &Expr, span: Span) -> Option<(String, Vec<Stmt>)> {
    let names = takes.trim().strip_prefix("let ")?.strip_suffix('=')?.trim();
    if names.contains(':') {
        return None;
    }

    let names: Vec<&str> = names.trim_matches(['(', ')']).split(", ").collect();
    let values = match value {
        Expr::Tuple(all) if names.len() > 1 => all.as_slice(),
        one => std::slice::from_ref(one),
    };
    if names.len() != values.len() {
        return None;
    }

    let mut pattern = pattern.to_owned();
    let mut lets = Vec::new();
    for (name, value) in names.into_iter().zip(values) {
        match value {
            Expr::Name(part) if !name.starts_with("mut ") => {
                pattern = with_word(&pattern, part, name);
            }

            value => {
                let (mutable, name) = match name.strip_prefix("mut ") {
                    Some(name) => (true, name),
                    None => (false, name),
                };
                let value = Some(value.clone());

                let kind = StmtKind::Let { mutable, name: name.to_owned(), ty: None, value };
                lets.push(Stmt { kind, span });
            }
        }
    }
    Some((pattern, lets))
}

/// A text of Rust with another word in place of one.
pub fn with_word(text: &str, from: &str, to: &str) -> String {
    let is_word = |one: char| one.is_alphanumeric() || one == '_';
    let mut out = String::new();
    let mut rest = text;

    while let Some(at) = rest.find(from) {
        let end = at + from.len();
        let is_whole = !rest[..at].ends_with(is_word) && !rest[end..].starts_with(is_word);
        out.push_str(&rest[..at]);
        out.push_str(if is_whole { to } else { from });
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// A pattern in which a field with the name of its part says it once.
pub fn said_once_in(pattern: &str, name: &str) -> String {
    let comma = pattern.replace(&format!(" {name}: {name},"), &format!(" {name},"));
    comma.replace(&format!(" {name}: {name} }}"), &format!(" {name} }}"))
}

/// Whether a line only leaves the block with this label.
pub(super) fn is_leave(label: &str, line: &Stmt) -> bool {
    matches!(&line.kind, StmtKind::Value(Expr::Leave { label: to, value: None }) if to == label)
}

/// Drops the way out at the end of these lines, which is where they go anyway.
pub(super) fn drop_leave(label: &str, lines: &mut Vec<Stmt>) {
    if lines.last().is_some_and(|line| is_leave(label, line)) {
        lines.pop();
    }
}

/// Whether these lines never reach their end.
pub(super) fn goes_away(lines: &[Stmt]) -> bool {
    lines.last().is_some_and(|line| match &line.kind {
        StmtKind::Return(_) | StmtKind::Break | StmtKind::Continue => true,
        StmtKind::ContinueAt(_) | StmtKind::Value(Expr::Leave { .. }) => true,
        StmtKind::If { body, otherwise, .. } => goes_away(body) && goes_away(otherwise),
        StmtKind::Match { takes: None, arms, .. } => arms.iter().all(|arm| goes_away(&arm.body)),
        _ => false,
    })
}
