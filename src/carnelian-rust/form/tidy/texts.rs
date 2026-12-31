//! Texts that stand right in the template that says them.

use std::collections::HashSet;

use crate::form::inline::{does, Does};
use crate::form::rust::{Expr, Helper, Stmt, StmtKind};
use crate::form::tidy::going::{each_block, each_value, times};

/// Writes the templates of these lines with the texts that are known, and what stops as an `assert!`.
pub fn texts(lines: &mut Vec<Stmt>) {
    let mut owned = HashSet::new();
    each_block(lines, &mut |lines| {
        for line in lines.iter() {
            if let StmtKind::Let { name, ty: Some(ty), .. } = &line.kind {
                if ty == "String" {
                    owned.insert(name.clone());
                }
            }
        }
    });

    each_block(lines, &mut |lines| {
        (1..lines.len()).rev().for_each(|at| said_there(lines, at));
        lines.iter_mut().for_each(|line| asserts(&mut line.kind));
    });

    each_value(lines, &mut |value| {
        if let Some(short) = unchanged(value) {
            *value = short;
        }
        if let Expr::Format { template, args, .. } | Expr::Assert { template, args, .. } = value {
            args.iter_mut().for_each(|arg| as_it_is(arg, &owned));
            fills(template, args);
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

/// A call without arguments.
fn asked<'a>(value: &'a Expr, method: &str) -> Option<&'a Expr> {
    match value {
        Expr::Method { on, name, args } if name == method && args.is_empty() => Some(on),
        _ => None,
    }
}

/// A scalar can be displayed directly in an unadorned hole.
fn scalar(value: &Expr) -> Option<Expr> {
    let part = asked(asked(value, "as_str")?, "to_string")?;
    match part {
        Expr::Int(_) | Expr::Help { helper: Helper::BoolText | Helper::Count, .. } => {
            Some(part.clone())
        }
        _ => None,
    }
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

/// A text of its own can say itself.
fn as_it_is(arg: &mut Expr, owned: &HashSet<String>) {
    let inner = match &*arg {
        Expr::Method { on, name, args } if name == "as_str" && args.is_empty() => on,
        Expr::Borrow(on) if matches!(**on, Expr::Format { .. }) => on,
        _ => return,
    };

    let is_own = match &**inner {
        Expr::Name(name) => owned.contains(name),
        Expr::Format { prints, .. } => !prints,
        _ => false,
    };
    if is_own {
        *arg = (**inner).clone();
    }
}

/// Puts texts that stand in the program, and templates of their own, where a template has a hole for them.
fn fills(template: &mut String, args: &mut Vec<Expr>) {
    let mut parts = holes(template);
    if parts.len() != args.len() * 2 + 1 {
        return;
    }

    let mut at = 0;
    while at < args.len() {
        let found = said_by(&args[at], &args[at + 1..]);
        let is_whole = parts[at * 2 + 1] == "{}";
        if is_whole {
            if let Some(value) = scalar(&args[at]) {
                args[at] = value;
            }
        }

        let fits = |(said, inner): &(String, Vec<Expr>)| holes(said).len() == inner.len() * 2 + 1;
        let Some((said, inner)) = found.filter(|found| is_whole && fits(found)) else {
            at += 1;
            continue;
        };

        let whole = format!("{}{said}{}", parts[at * 2], parts[at * 2 + 2]);
        parts.splice(at * 2..at * 2 + 3, holes(&whole));
        args.splice(at..=at, inner);
    }
    *template = parts.concat();
}

/// The template and the values of something that can stand in another template, before the ones `behind` it.
fn said_by(arg: &Expr, behind: &[Expr]) -> Option<(String, Vec<Expr>)> {
    match arg {
        Expr::Text(text) => Some((text.replace('{', "{{").replace('}', "}}"), Vec::new())),
        // It says something before the others are worked out, which must not change that.
        Expr::Format { prints: false, template, args } => {
            let is_quiet = behind.iter().all(|arg| does(arg) <= Does::Looks);
            (is_quiet || args.is_empty()).then(|| (template.clone(), args.clone()))
        }
        _ => None,
    }
}

/// A template as what it says and its holes, by turns. The first and the last are what it says.
fn holes(template: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut all = template.chars().peekable();

    while let Some(one) = all.next() {
        let is_twice = matches!(one, '{' | '}') && all.peek() == Some(&one);
        match one {
            '{' if !is_twice => {
                let inside: String = all.by_ref().take_while(|one| *one != '}').collect();
                parts.push(format!("{{{inside}}}"));
                parts.push(String::new());
            }

            one => {
                if let Some(said) = parts.last_mut() {
                    said.push(one);
                    said.extend(is_twice.then(|| all.next()).flatten());
                }
            }
        }
    }
    parts
}
