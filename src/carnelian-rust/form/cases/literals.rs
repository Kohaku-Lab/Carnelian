//! Literal patterns whose plain tests refer to one already evaluated subject.

use std::collections::HashMap;

use super::chain::{chain, drop_leave, goes_away, is_leave};
use crate::form::inline::holds;
use crate::form::rust::{Arm, Expr, Sign, Stmt, StmtKind};
use crate::program::{self, Case, Comparison};
use crate::source::Span;

/// Only source matches with literal patterns may supply these labelled alternatives.
#[derive(Default)]
pub(super) struct Groups<'a>(HashMap<Span, Group<'a>>);

/// The tested arms and whether a final wildcard stands behind them.
#[derive(Clone, Copy)]
struct Group<'a> {
    tests: &'a [program::Arm],
    wildcard: bool,
    text: bool,
}

impl<'a> Groups<'a> {
    /// Keep the boundaries of a source match even when all its arms return and its outer label is gone.
    pub(super) fn collect(&mut self, lines: &'a [program::Stmt]) {
        for line in lines {
            for block in line.blocks() {
                self.collect(block);
            }
            let program::StmtKind::Match { arms, subject } = &line.kind else { continue };
            let wildcard =
                matches!(arms.last(), Some(program::Arm { case: Case::Any, guard: None, .. }));
            let tests = &arms[..arms.len() - usize::from(wildcard)];

            if arms.len() >= 2 && tests.iter().all(|arm| literal(&arm.case)) {
                let text = subject.ty == crate::types::Type::Str;
                self.0.insert(line.span, Group { tests, wildcard, text });
            }
        }
    }

    /// Replace exactly the statements of one match, never just its first few branches.
    pub(super) fn replace(&self, lines: &mut Vec<Stmt>, at: usize) {
        let line = &lines[at];
        let Some(group) = self.0.get(&line.span) else { return };
        let Some((kind, terminal)) = group.at(&lines[at..]) else { return };
        if terminal {
            lines.truncate(at + 1);
        }
        lines[at].kind = kind;
    }
}

/// Patterns that can be written directly in a Rust match.
fn literal(case: &Case) -> bool {
    match case {
        Case::Int(_) | Case::Bool(_) | Case::Text(_) => true,
        Case::Either(all) => all.iter().all(literal),
        _ => false,
    }
}

impl Group<'_> {
    /// Only take a whole group: a labelled block or the tail whose every arm exits.
    fn at(&self, lines: &[Stmt]) -> Option<(StmtKind, bool)> {
        let first = lines.first()?;
        let StmtKind::Value(Expr::Labelled { label, body, end: None }) = &first.kind else {
            return None;
        };
        if let Some(kind) = self.matched(label, body, first.span) {
            return Some((kind, false));
        }
        Some((self.matched("", lines, first.span)?, true))
    }

    /// Each tested block must still leave exactly the way the checked arm did.
    fn matched(&self, out: &str, lines: &[Stmt], span: Span) -> Option<StmtKind> {
        let (blocks, rest) = lines.split_at_checked(self.tests.len())?;
        let mut subject = None;
        let mut arms = Vec::new();
        for (block, tested) in blocks.iter().zip(self.tests) {
            if block.span != span {
                return None;
            }
            let arm = arm(out, block, tested, &mut subject)?;
            arms.push(arm);
        }

        if self.wildcard {
            let mut body = rest.to_vec();
            if out.is_empty() && (!goes_away(rest) || rest.iter().any(|s| s.span.end > span.end)) {
                return None;
            }
            drop_leave(out, &mut body);
            arms.push(Arm { pattern: "_".to_owned(), guard: None, body });
        } else if !matches!(rest, [Stmt {kind: StmtKind::Value(Expr::Name(n)), ..}] if n == "unreachable!()")
        {
            return None;
        }

        if !out.is_empty() && arms.iter().flat_map(|arm| &arm.body).any(|s| s.leaves(out)) {
            return None;
        }

        // An inlined item may be `&String`. Equality accepts that, a string pattern needs `&str`.
        let subject = match subject? {
            name @ Expr::Name(_) if self.text => name.cast("&str"),
            other => other,
        };
        Some(StmtKind::Match { takes: None, subject, arms, at: None })
    }
}

/// The first question is the pattern. A second question, if present, is its guard.
fn arm(out: &str, block: &Stmt, tested: &program::Arm, subject: &mut Option<Expr>) -> Option<Arm> {
    let StmtKind::Value(Expr::Labelled { label, body, end: None }) = &block.kind else {
        return None;
    };
    let (first, mut rest) = body.split_first()?;
    let pattern = match &tested.case {
        Case::Either(all) => alternatives(first, label, subject, all)?,
        case => pattern(failed(first, label)?, subject, case)?,
    };

    let guard = if tested.guard.is_some() {
        let (condition, tail) = guarded(rest, label)?;
        rest = tail;
        Some(condition)
    } else {
        None
    };

    if !goes_away(rest) || rest.iter().any(|line| line.leaves(label)) {
        return None;
    }
    let mut body = rest.to_vec();
    drop_leave(out, &mut body);
    Some(Arm { pattern, guard, body })
}

/// A guard must give its result directly, or through one boolean temporary.
fn guarded<'a>(lines: &'a [Stmt], label: &str) -> Option<(Expr, &'a [Stmt])> {
    let (first, rest) = lines.split_first()?;
    if let Some(condition) = failed(first, label) {
        return (!holds(condition)).then(|| (condition.clone(), rest));
    }
    let StmtKind::Let { name, value: Some(value), mutable: false, .. } = &first.kind else {
        return None;
    };
    let (test, rest) = rest.split_first()?;
    let Expr::Name(used) = failed(test, label)? else { return None };
    (name == used && !holds(value) && !rest.iter().any(|s| s.says(name)))
        .then(|| (value.clone(), rest))
}

/// A failed test leaves this arm without doing anything else.
fn failed<'a>(line: &'a Stmt, label: &str) -> Option<&'a Expr> {
    let StmtKind::If { condition: Expr::Not(cond), body, otherwise } = &line.kind else {
        return None;
    };
    (otherwise.is_empty() && matches!(body.as_slice(), [one] if is_leave(label, one)))
        .then_some(cond)
}

/// A chain of alternatives can only succeed or continue with the next arm.
fn alternatives(
    first: &Stmt,
    label: &str,
    subject: &mut Option<Expr>,
    cases: &[Case],
) -> Option<String> {
    let StmtKind::Value(Expr::Labelled { label: end, body, end: None }) = &first.kind else {
        return None;
    };
    let lines = chain(end, body)?;
    let mut rest = lines.as_slice();
    let mut patterns = Vec::new();

    while let [Stmt { kind: StmtKind::If { condition, body, otherwise }, .. }] = rest {
        if !body.is_empty() {
            return None;
        }
        let spelling = pattern(condition, subject, cases.get(patterns.len())?)?;
        if patterns.contains(&spelling) {
            return None;
        }
        patterns.push(spelling);
        rest = otherwise;
    }

    let leaves = matches!(rest, [line] if is_leave(label, line));
    (patterns.len() == cases.len() && leaves).then(|| patterns.join(" | "))
}

/// Text that is owned by the function is compared through a slice, not moved out.
fn subject_name(expr: &Expr) -> Option<(&str, bool)> {
    match expr {
        Expr::Name(name) => Some((name, false)),
        Expr::Method { on, name, args } if name == "as_str" && args.is_empty() => {
            let Expr::Name(source) = on.as_ref() else { return None };
            Some((source, true))
        }
        _ => None,
    }
}

/// A comparison between the same name and a literal, without borrowing a guard or running a call.
fn pattern(test: &Expr, subject: &mut Option<Expr>, case: &Case) -> Option<String> {
    let Expr::Binary { sign: Sign::Comparison(Comparison::Equal), left, right } = test else {
        return None;
    };
    let name = subject_name(left)?;
    let on = subject.get_or_insert_with(|| (**left).clone());
    if subject_name(on)? != name {
        return None;
    }

    match (right.as_ref(), case) {
        (Expr::Int(n), Case::Int(written)) if n == written => Some(n.to_string()),
        (Expr::Name(name), Case::Int(n)) if *name == format!("{n}_i64") => Some(name.clone()),
        (Expr::Bool(b), Case::Bool(written)) if b == written => Some(b.to_string()),
        (Expr::Text(text), Case::Text(written)) if text == written => Some(format!("{text:?}")),
        _ => None,
    }
}
