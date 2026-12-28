//! Blocks and the lines in them.

use crate::syntax::tree::{Expr, Stmt, StmtKind};
use crate::syntax::writer::declarations::type_name;
use crate::syntax::writer::values::{pattern, value};

/// Lines that stand `deep` steps from the left edge.
pub fn block(lines: &[Stmt], deep: usize) -> String {
    lines.iter().map(|line| statement(line, deep)).collect()
}

/// One line with its indentation, and the block that belongs to it.
fn statement(line: &Stmt, deep: usize) -> String {
    let space = "    ".repeat(deep);

    match &line.kind {
        StmtKind::If { branches, otherwise } => {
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

        StmtKind::While { condition, body } => {
            format!("{space}while {}:\n{}", value(condition, 0), block(body, deep + 1))
        }
        StmtKind::For { target, source, body } => {
            let (target, source) = (pattern(target), value(source, 0));
            format!("{space}for {target} in {source}:\n{}", block(body, deep + 1))
        }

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

/// A line without a block, without its indentation.
fn simple(line: &Stmt) -> String {
    let set = |place: &Expr, mark: &str, given: &Expr| {
        format!("{} {mark} {}", value(place, 0), value(given, 0))
    };

    match &line.kind {
        StmtKind::Break => "break".to_owned(),
        StmtKind::Continue => "continue".to_owned(),
        StmtKind::Return(None) => "return".to_owned(),
        StmtKind::Return(Some(given)) => format!("return {}", value(given, 0)),
        StmtKind::Raise(error) => format!("raise {}", value(error, 0)),
        StmtKind::Delete(place) => format!("del {}", value(place, 0)),
        StmtKind::Value(alone) => value(alone, 0),

        StmtKind::Assign { name, ty, value: given } => {
            let ty = ty.as_ref().map_or(String::new(), |ty| format!(": {}", type_name(ty)));
            format!("{}{ty} = {}", name.text, value(given, 0))
        }
        StmtKind::Put { place, value: given } => set(place, "=", given),
        StmtKind::Update { place, op, value: given } => set(place, op.update_mark(), given),
        _ => "pass".to_owned(),
    }
}
