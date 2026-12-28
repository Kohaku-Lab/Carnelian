//! What can be seen in lines before they are checked.

use std::collections::BTreeMap;

use crate::syntax::tree::{ExprKind, Name, Stmt, StmtKind};

/// A name that is said.
#[derive(Clone, Debug)]
pub struct Mention {
    pub name: String,
    pub at: usize,
}

/// Every name that these lines look at. A name that only gets a value is not among them.
pub fn mentions(lines: &[Stmt]) -> Vec<Mention> {
    let mut found = Vec::new();

    for line in lines {
        for value in line.values() {
            value.walk(&mut |one| {
                if let ExprKind::Name(name) = &one.kind {
                    found.push(Mention { name: name.clone(), at: one.span.start });
                }
            });
        }
        line.blocks().into_iter().for_each(|block| found.extend(mentions(block)));
    }

    found
}

/// The names that have a value after these branches, whichever of them was taken.
pub fn given_everywhere<'a>(branches: &[&'a [Stmt]]) -> BTreeMap<&'a str, &'a Name> {
    let mut reached = branches.iter().filter(|lines| !ends(lines)).map(|lines| given(lines));
    let Some(mut names) = reached.next() else {
        return BTreeMap::new();
    };

    for others in reached {
        names.retain(|name, _| others.contains_key(name));
    }
    names
}

/// The names that these lines give a value for sure.
fn given(lines: &[Stmt]) -> BTreeMap<&str, &Name> {
    let mut names = BTreeMap::new();

    for line in lines {
        match &line.kind {
            StmtKind::Assign { name, .. } => {
                names.entry(name.text.as_str()).or_insert(name);
            }

            StmtKind::If { branches, otherwise } if !otherwise.is_empty() => {
                let branches = branches.iter().map(|(_, body)| body.as_slice());
                let all: Vec<&[Stmt]> = branches.chain([otherwise.as_slice()]).collect();
                names.extend(given_everywhere(&all));
            }
            _ => {}
        }
    }

    names
}

/// Whether the line after these is never reached.
fn ends(lines: &[Stmt]) -> bool {
    lines.iter().any(|line| match &line.kind {
        StmtKind::Return(_) | StmtKind::Raise(_) | StmtKind::Break | StmtKind::Continue => true,
        StmtKind::If { branches, otherwise } => {
            ends(otherwise) && branches.iter().all(|(_, body)| ends(body))
        }
        _ => false,
    })
}
