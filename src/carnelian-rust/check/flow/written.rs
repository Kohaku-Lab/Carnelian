//! What can be seen in lines before they are checked.

use std::collections::BTreeMap;

use crate::syntax::tree::{Expr, ExprKind, Name, Stmt, StmtKind};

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
        if let StmtKind::Function(one) = &line.kind {
            found.extend(mentions(&one.body));
        }
    }

    found
}

/// Names, each with where it gets its first value.
type Given<'a> = BTreeMap<&'a str, Name>;

/// The names that have a value after these branches, whichever of them was taken.
pub fn given_everywhere<'a>(branches: &[&'a [Stmt]]) -> Given<'a> {
    let reached = branches.iter().filter(|lines| !ends(lines));
    in_all(reached.map(|lines| given(lines)))
}

/// The names that have a value after a line, on every way through it.
pub fn given_by(line: &Stmt) -> Given<'_> {
    given(std::slice::from_ref(line))
}

/// The names that all of these have.
fn in_all<'a>(mut ways: impl Iterator<Item = Given<'a>>) -> Given<'a> {
    let mut names = ways.next().unwrap_or_default();
    ways.for_each(|others| names.retain(|name, _| others.contains_key(name)));
    names
}

/// The names that these lines give a value for sure.
fn given(lines: &[Stmt]) -> Given<'_> {
    let mut names: Given = BTreeMap::new();

    for line in lines {
        let found = match &line.kind {
            // What a `with` holds ends with it.
            StmtKind::Assign { name, .. } if name.text.starts_with("with.") => Given::new(),
            StmtKind::Assign { name, .. } => Given::from([(name.text.as_str(), name.clone())]),
            StmtKind::Unpack { target, .. } => {
                target.leaves().into_iter().filter_map(as_name).collect()
            }
            StmtKind::With { body, .. } => given(body),

            StmtKind::If { branches, otherwise } if !otherwise.is_empty() => {
                let branches = branches.iter().map(|(_, body)| body.as_slice());
                let all: Vec<&[Stmt]> = branches.chain([otherwise.as_slice()]).collect();
                given_everywhere(&all)
            }
            StmtKind::Match { arms, .. } => {
                let all: Vec<&[Stmt]> = arms.iter().map(|arm| arm.body.as_slice()).collect();
                given_everywhere(&all)
            }

            StmtKind::Try { body, handlers, otherwise, finally } => {
                let through = (!ends(body) && !ends(otherwise)).then(|| {
                    let mut names = given(body);
                    names.extend(given(otherwise));
                    names
                });
                let caught = handlers.iter().filter(|one| !ends(&one.body));
                let caught = caught.map(|one| given(&one.body));

                let mut names = in_all(through.into_iter().chain(caught));
                names.extend(given(finally));
                names
            }
            _ => continue,
        };
        found.into_iter().for_each(|(name, first)| {
            names.entry(name).or_insert(first);
        });
    }
    names
}

/// A name that stands where a value could.
fn as_name(one: &Expr) -> Option<(&str, Name)> {
    match &one.kind {
        ExprKind::Name(text) => Some((text, Name { text: text.clone(), span: one.span })),
        _ => None,
    }
}

/// Whether the line after these is never reached.
fn ends(lines: &[Stmt]) -> bool {
    lines.iter().any(|line| match &line.kind {
        StmtKind::Return(_) | StmtKind::Raise { .. } | StmtKind::Break | StmtKind::Continue => true,
        StmtKind::If { branches, otherwise } => {
            ends(otherwise) && branches.iter().all(|(_, body)| ends(body))
        }

        StmtKind::Match { arms, .. } => arms.iter().all(|arm| ends(&arm.body)),
        StmtKind::With { body, .. } => ends(body),
        StmtKind::Try { body, handlers, otherwise, finally } => {
            let is_through = ends(body) || ends(otherwise);
            ends(finally) || is_through && handlers.iter().all(|one| ends(&one.body))
        }
        _ => false,
    })
}
