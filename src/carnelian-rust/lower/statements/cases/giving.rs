//! A `match` that gives a value to one name.

use crate::lower::forms::{Expr, Stmt, StmtKind};

/// `let name; match ... { ... => name = value }` as `let name = match ... { ... => value };`.
pub fn give_from_match(lines: Vec<Stmt>) -> Vec<Stmt> {
    let mut out: Vec<Stmt> = Vec::new();

    for mut line in lines {
        let declared = match out.last().map(|line| &line.kind) {
            Some(StmtKind::Let { mutable, name, ty: None, value: None }) => {
                Some((*mutable, name.clone()))
            }
            _ => None,
        };

        if let (StmtKind::Match { takes, arms, .. }, Some((mutable, name))) =
            (&mut line.kind, declared)
        {
            if arms.iter().all(|arm| gives(&arm.body, &name).is_some()) {
                arms.iter_mut().for_each(|arm| give(&mut arm.body));
                let word = if mutable { "let mut" } else { "let" };
                *takes = Some(format!("{word} {name} = "));
                out.pop();
            }
        }

        out.push(line);
    }
    out
}

/// Whether only the last of these lines gives a value to `name`, or none is ever at its end.
fn gives(lines: &[Stmt], name: &str) -> Option<()> {
    let is_it = |place: &Expr| matches!(place, Expr::Name(one) if one == name);
    let (last, before) = lines.split_last()?;
    if before.iter().any(|line| line.says(name)) {
        return None;
    }

    match &last.kind {
        StmtKind::Assign { place, .. } if is_it(place) => Some(()),
        StmtKind::Return(_) | StmtKind::Break | StmtKind::Continue => Some(()),
        _ => None,
    }
}

/// Lets the last of these lines give its value to what is around them.
fn give(lines: &mut [Stmt]) {
    if let Some(last) = lines.last_mut() {
        if let StmtKind::Assign { value, .. } = &last.kind {
            last.kind = StmtKind::Last(value.clone());
        }
    }
}
