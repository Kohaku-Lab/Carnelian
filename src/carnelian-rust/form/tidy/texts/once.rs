//! Texts that are there once, and an `assert!` for what stops.

use std::collections::HashSet;

use crate::form::questions::Known;
use crate::form::rust::{printed, Expr, Stmt, StmtKind};
use crate::form::tidy::going::{each_block, each_value, times};
use crate::form::tidy::texts::filling::{asked, fills};

/// Writes the templates of these lines with the texts that are known, and what stops as an `assert!`. Nobody changes what
/// has a name of `known.fixed`.
pub fn texts(lines: &mut Vec<Stmt>, known: &Known) {
    each_block(lines, &mut |lines| {
        (1..lines.len()).rev().for_each(|at| said_there(lines, at));
        lines.iter_mut().for_each(|line| asserts(&mut line.kind));
    });

    each_value(lines, &mut |value| {
        if let Some(short) = unchanged(value) {
            *value = short;
        }

        if let Expr::Format { template, args, .. } | Expr::Assert { template, args, .. } = value {
            args.iter_mut().for_each(as_it_is);
            fills(template, args, &known.fixed);
            args.iter_mut().for_each(as_it_is);
        }

        if let Some(text) = once(value, &known.texts) {
            *value = text;
        }
    });
}

/// A text lent by an expression that already gives a fresh String.
fn unchanged(value: &Expr) -> Option<Expr> {
    let text = asked(asked(value, "to_string")?, "as_str")?;
    let gives_text = matches!(text, Expr::Format { prints: false, .. })
        || asked(text, "to_string").is_some()
        || asked(text, "to_owned").is_some_and(|one| asked(one, "as_str").is_some());
    gives_text.then(|| text.clone())
}

/// The text of a value that is a text of its own already. `makers` are the functions that give one.
fn once(value: &Expr, makers: &HashSet<String>) -> Option<Expr> {
    let Expr::Format { prints: false, template, args } = value else { return None };
    let [text] = args.as_slice() else { return None };
    let is_made = |name: &str| makers.contains(name.rsplit("::").next().unwrap_or(name));

    let is_own = match text {
        Expr::Format { prints, .. } => !prints,
        Expr::Method { name, .. } => {
            name == "to_owned" || name == "to_string" || is_made(printed(name))
        }
        Expr::Call { function, .. } => is_made(function),
        _ => false,
    };
    (is_own && template == "{}").then(|| text.clone())
}

/// `let said = format!(...); panic!("...", &said)` in one line.
fn said_there(lines: &mut Vec<Stmt>, at: usize) {
    let Some([before, line, rest @ ..]) = lines.get(at - 1..) else { return };
    let StmtKind::Let { name, value: Some(said @ Expr::Format { prints: false, .. }), .. } =
        &before.kind
    else {
        return;
    };
    let StmtKind::Value(Expr::Assert { args, .. }) = &line.kind else { return };
    let is_it = |arg: &Expr| matches!(arg, Expr::Borrow(one) if matches!(&**one, Expr::Name(one) if one == name));
    let [arg] = args.as_slice() else { return };
    if !is_it(arg) || times(rest, name) > 0 {
        return;
    }

    let said = said.clone();
    if let StmtKind::Value(Expr::Assert { args, .. }) = &mut lines[at].kind {
        args[0] = said;
    }
    lines.remove(at - 1);
}

/// `if !holds { panic!(...) }` as `assert!(holds, ...)`.
fn asserts(line: &mut StmtKind) {
    let StmtKind::If { condition: Expr::Not(asked), body, otherwise } = line else { return };
    let [Stmt { kind: StmtKind::Value(Expr::Assert { condition, template, args }), .. }] =
        body.as_slice()
    else {
        return;
    };
    if !matches!(**condition, Expr::Bool(false)) || !otherwise.is_empty() {
        return;
    }

    let (condition, template, args) = (asked.clone(), template.clone(), args.clone());
    *line = StmtKind::Value(Expr::Assert { condition, template, args });
}

/// A text of its own can say itself. A constant that is made when somebody asks for it cannot.
fn as_it_is(arg: &mut Expr) {
    let inner = match &*arg {
        Expr::Method { on, name, args } if name == "as_str" && args.is_empty() => on,
        Expr::Borrow(on) if matches!(**on, Expr::Format { .. }) => on,
        _ => return,
    };

    let is_own = match &**inner {
        Expr::Name(name) => !name.contains(|one: char| one.is_ascii_uppercase()),
        Expr::Format { prints, .. } => !prints,
        Expr::Text(_) | Expr::Field { .. } | Expr::Method { .. } | Expr::Call { .. } => true,
        Expr::Help { .. } => true,
        _ => false,
    };
    if is_own {
        *arg = (**inner).clone();
    }
}
