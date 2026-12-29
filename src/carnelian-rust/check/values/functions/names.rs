//! The names that lines give a value. In a function in another one they are its own.

use crate::syntax::tree::{Case, CaseKind, ExprKind, Stmt, StmtKind};

/// Every name that gets a value in these lines and in the blocks below them.
pub fn given_in(lines: &[Stmt]) -> Vec<String> {
    let mut found = Vec::new();

    for line in lines {
        match &line.kind {
            StmtKind::Assign { name, .. } => found.push(name.text.clone()),
            StmtKind::Unpack { target, rest: _, value: _ } => {
                found.extend(target.leaves().into_iter().filter_map(|one| match &one.kind {
                    ExprKind::Name(name) => Some(name.clone()),
                    _ => None,
                }));
            }

            StmtKind::For { target, .. } => {
                found.extend(target.names().into_iter().map(|name| name.text.clone()));
            }
            StmtKind::With { items, .. } => {
                found
                    .extend(items.iter().filter_map(|item| Some(item.name.as_ref()?.text.clone())));
            }

            StmtKind::Try { handlers, .. } => {
                let names = handlers.iter().filter_map(|one| Some(one.name.as_ref()?.text.clone()));
                found.extend(names);
            }
            StmtKind::Match { arms, .. } => {
                arms.iter().for_each(|arm| in_case(&arm.case, &mut found))
            }
            StmtKind::Function(one) => found.push(one.name.text.clone()),
            _ => {}
        }

        line.blocks().into_iter().for_each(|block| found.extend(given_in(block)));
    }

    found
}

/// The names in a case.
fn in_case(case: &Case, found: &mut Vec<String>) {
    match &case.kind {
        CaseKind::Name(name) | CaseKind::As(_, name) | CaseKind::Rest(Some(name)) => {
            found.push(name.text.clone());
        }
        _ => {}
    }
    case.children().into_iter().for_each(|one| in_case(one, found));
}
