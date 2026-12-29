//! `match` and its cases.

use crate::syntax::tree::{Arm, Case, CaseKind, CasePart, Expr, Name, Stmt, StmtKind};
use crate::syntax::writer::declarations::type_name;
use crate::syntax::writer::statements::block;
use crate::syntax::writer::values::{bare, value};

/// A `match` that stands `deep` steps from the left edge.
pub fn cases(subject: &Expr, arms: &[Arm], is_value: bool, deep: usize) -> String {
    let space = "    ".repeat(deep);
    let takes = arms.first().filter(|_| is_value).and_then(|arm| arm.body.first());
    let takes = takes.map_or(String::new(), taker);

    let mut out = format!("{space}{takes}match {}:\n", bare(subject));
    for arm in arms {
        let guard =
            arm.guard.as_ref().map_or(String::new(), |one| format!(" if {}", value(one, 0)));
        let head = format!("{space}    case {}{guard}:", case(&arm.case));

        out += &match arm.body.first().filter(|_| is_value).and_then(given) {
            Some(given) => format!("{head} {}\n", value(given, 0)),
            None => format!("{head}\n{}", block(&arm.body, deep + 2)),
        };
    }
    out
}

/// What stands before a `match` that gives a value.
fn taker(line: &Stmt) -> String {
    match &line.kind {
        StmtKind::Return(_) => "return ".to_owned(),
        StmtKind::Assign { name, ty, .. } => {
            let ty = ty.as_ref().map_or(String::new(), |ty| format!(": {}", type_name(ty)));
            format!("{}{ty} = ", name.text)
        }
        StmtKind::Put { place, .. } => format!("{} = ", value(place, 0)),
        _ => String::new(),
    }
}

/// The value that such a line takes.
fn given(line: &Stmt) -> Option<&Expr> {
    match &line.kind {
        StmtKind::Return(given) => given.as_ref(),
        StmtKind::Assign { value, .. } | StmtKind::Put { value, .. } => Some(value),
        _ => None,
    }
}

/// What stands behind `case`.
pub fn case(one: &Case) -> String {
    match &one.kind {
        CaseKind::Any => "_".to_owned(),
        CaseKind::Name(name) => name.text.clone(),
        CaseKind::Value(written) => value(written, 0),
        CaseKind::Rest(name) => {
            format!("*{}", name.as_ref().map_or("_", |name| name.text.as_str()))
        }

        CaseKind::List(all) => format!("[{}]", list(all)),
        CaseKind::Tuple(all) if all.len() == 1 => format!("({},)", list(all)),
        CaseKind::Tuple(all) => format!("({})", list(all)),
        CaseKind::Made { path, parts } => {
            let path: Vec<&str> = path.iter().map(|name: &Name| name.text.as_str()).collect();
            let parts = parts.as_ref().map(|parts| parts.iter().map(part).collect::<Vec<_>>());
            let parts = parts.map_or(String::new(), |parts| format!("({})", parts.join(", ")));
            format!("{}{parts}", path.join("."))
        }

        CaseKind::Either(all) => all.iter().map(inner).collect::<Vec<_>>().join(" | "),
        CaseKind::As(inside, name) => {
            let inside = match inside.kind {
                CaseKind::As(..) => inner(inside),
                _ => case(inside),
            };
            format!("{inside} as {}", name.text)
        }
    }
}

/// Cases with commas between them.
fn list(all: &[Case]) -> String {
    all.iter().map(case).collect::<Vec<_>>().join(", ")
}

/// A case beside others, with brackets where it has several words of its own.
fn inner(one: &Case) -> String {
    match one.kind {
        CaseKind::Either(_) | CaseKind::As(..) => format!("({})", case(one)),
        _ => case(one),
    }
}

/// A case for a part of an object.
fn part(one: &CasePart) -> String {
    match &one.name {
        Some(name) => format!("{}={}", name.text, case(&one.case)),
        None => case(&one.case),
    }
}
