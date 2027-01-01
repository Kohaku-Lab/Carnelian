//! Blocks and the lines in them.

use crate::syntax::tree::{Expr, ExprKind, Handler, Stmt, StmtKind, Target};
use crate::syntax::writer::cases::cases;
use crate::syntax::writer::declarations::{function, type_name};
use crate::syntax::writer::values::{bare, pattern, value, TIGHTEST};

/// The target names, including a possible `*` and singleton comma.
fn targets(target: &Expr, rest: Option<usize>) -> String {
    let (ExprKind::Tuple(names), Some(rest)) = (&target.kind, rest) else { return bare(target) };
    let parts = names.iter().enumerate().map(|(i, name)| {
        let prefix = if i == rest { "*" } else { "" };
        format!("{prefix}{}", value(name, 0))
    });

    let comma = if names.len() == 1 { "," } else { "" };
    format!("{}{comma}", parts.collect::<Vec<_>>().join(", "))
}

/// Lines that stand `deep` steps from the left edge.
pub fn block(lines: &[Stmt], deep: usize) -> String {
    lines.iter().map(|line| statement(line, deep)).collect()
}

/// One line with its indentation, and the block that belongs to it.
fn statement(line: &Stmt, deep: usize) -> String {
    let space = "    ".repeat(deep);

    match &line.kind {
        StmtKind::If { branches, otherwise } => branches_text(branches, otherwise, deep),

        StmtKind::While { condition, body } => {
            format!("{space}while {}:\n{}", value(condition, 0), block(body, deep + 1))
        }
        StmtKind::For { target: Target::Name(name), source, .. }
            if name.text.starts_with("yield.") =>
        {
            format!("{space}yield from {}\n", value(source, 0))
        }
        StmtKind::For { target, source, body } => {
            let (target, source) = (pattern(target), value(source, 0));
            format!("{space}for {target} in {source}:\n{}", block(body, deep + 1))
        }

        StmtKind::Together(body) => format!("{space}together:\n{}", block(body, deep + 1)),
        StmtKind::With { items, body } => {
            let items = items.iter().map(context);
            let items = items.collect::<Vec<String>>().join(", ");
            format!("{space}with {items}:\n{}", block(body, deep + 1))
        }

        StmtKind::Try { body, handlers, otherwise, finally } => {
            let mut out = format!("{space}try:\n{}", block(body, deep + 1));
            out.extend(handlers.iter().map(|one| handler(one, deep)));
            for (word, lines) in [("else", otherwise), ("finally", finally)] {
                if !lines.is_empty() {
                    out += &format!("{space}{word}:\n{}", block(lines, deep + 1));
                }
            }
            out
        }
        StmtKind::Function(one) => function(one, deep),
        StmtKind::Match { subject, arms, is_value } => cases(subject, arms, *is_value, deep),

        StmtKind::Rust(lines) => {
            let lines = lines.iter().map(|line| match line.text.is_empty() || line.in_text {
                true => format!("{}\n", line.text),
                false => format!("{space}    {}\n", line.text),
            });
            format!("{space}rust:\n{}", lines.collect::<String>())
        }
        _ => format!("{space}{}\n", simple(line)),
    }
}

/// A single manager. Parentheses keep a sequence target separate from the next manager.
fn context(item: &crate::syntax::tree::WithItem) -> String {
    let Some(target) = &item.target else { return value(&item.value, 0) };
    let mut text = pattern(target);
    if matches!(target, Target::Several(_)) {
        text = format!("({text})");
    }
    format!("{} as {text}", value(&item.value, TIGHTEST))
}

/// `if`, `elif` and `else` with their lines.
fn branches_text(branches: &[(Expr, Vec<Stmt>)], otherwise: &[Stmt], deep: usize) -> String {
    let space = "    ".repeat(deep);
    let mut out = String::new();
    for (at, (condition, body)) in branches.iter().enumerate() {
        let word = if at == 0 { "if" } else { "elif" };
        let condition = value(condition, 0);
        out += &format!("{space}{word} {condition}:\n{}", block(body, deep + 1));
    }

    if !otherwise.is_empty() {
        out += &format!("{space}else:\n{}", block(otherwise, deep + 1));
    }
    out
}

/// `except errors as name:` with its lines.
fn handler(one: &Handler, deep: usize) -> String {
    let space = "    ".repeat(deep);
    let errors: Vec<&str> = one.errors.iter().map(|name| name.text.as_str()).collect();
    let errors = match errors[..] {
        [only] => only.to_owned(),
        _ => format!("({})", errors.join(", ")),
    };
    let name = one.name.as_ref().map_or(String::new(), |name| format!(" as {}", name.text));
    format!("{space}except {errors}{name}:\n{}", block(&one.body, deep + 1))
}

/// A line without a block, without its indentation.
fn simple(line: &Stmt) -> String {
    let set = |place: &Expr, mark: &str, given: &Expr| {
        format!("{} {mark} {}", value(place, 0), bare(given))
    };

    match &line.kind {
        StmtKind::Break => "break".to_owned(),
        StmtKind::Continue => "continue".to_owned(),
        StmtKind::Yield(item) => format!("yield {}", bare(item)),
        StmtKind::Return(None) => "return".to_owned(),
        StmtKind::Return(Some(given)) => format!("return {}", bare(given)),
        StmtKind::Raise { error: Expr { kind: ExprKind::None, .. }, .. } => "raise".to_owned(),
        StmtKind::Raise { error, cause } => {
            let cause =
                cause.as_ref().map_or(String::new(), |one| format!(" from {}", value(one, 0)));
            format!("raise {}{cause}", value(error, 0))
        }

        StmtKind::Delete(place) => format!("del {}", bare(place)),
        StmtKind::Chain { targets, value } => {
            let parts = targets.iter().map(pattern).collect::<Vec<_>>();
            format!("{} = {}", parts.join(" = "), bare(value))
        }
        StmtKind::Value(alone) => value(alone, 0),

        StmtKind::Declare { name, ty } => format!("{}: {}", name.text, type_name(ty)),
        StmtKind::Assign { name, ty, value: given } => {
            let ty = ty.as_ref().map_or(String::new(), |ty| format!(": {}", type_name(ty)));
            format!("{}{ty} = {}", name.text, bare(given))
        }
        StmtKind::Unpack { target, rest, value } => {
            format!("{} = {}", targets(target, *rest), bare(value))
        }

        StmtKind::Assert { condition, message } => {
            let message =
                message.as_ref().map_or(String::new(), |one| format!(", {}", value(one, 0)));
            format!("assert {}{message}", value(condition, 0))
        }

        StmtKind::Put { place, value: given } => set(place, "=", given),
        StmtKind::Update { place, op, value: given } => set(place, op.update_mark(), given),
        _ => "pass".to_owned(),
    }
}
