//! What can be seen in lines before they are checked.

use std::collections::BTreeMap;

use crate::check::declarations::ENTERED;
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

/// A name for what a `with` holds.
#[derive(Clone, Debug)]
pub struct Entered {
    pub name: String,
    /// Where it gets its meaning.
    pub at: usize,
    /// Where the lines of the `with` are over.
    pub end: usize,
}

/// Every name for what a `with` holds.
pub fn entered(lines: &[Stmt]) -> Vec<Entered> {
    let mut found = Vec::new();

    for (number, line) in lines.iter().enumerate() {
        if let Some(name) = entered_by(line) {
            // The lines of the `with` come right behind.
            let end = lines.get(number + 1).map_or(line.span.end, |lines| lines.span.end);
            found.push(Entered { name: name.text.clone(), at: name.span.start, end });
        }

        line.blocks().into_iter().for_each(|block| found.extend(entered(block)));
    }

    found
}

/// The name that gets what a `with` holds on this line.
fn entered_by(line: &Stmt) -> Option<&Name> {
    let StmtKind::Assign { name, value, .. } = &line.kind else {
        return None;
    };
    let ExprKind::Call { callee, .. } = &value.kind else {
        return None;
    };
    matches!(&callee.kind, ExprKind::Name(word) if word == ENTERED).then_some(name)
}

/// Whether a line is a call that never comes back.
type Exits<'a> = &'a dyn Fn(&Expr) -> bool;

/// Names, each with where it gets its first value.
pub type Given<'a> = BTreeMap<&'a str, Name>;

/// The names that have a value after these branches, whichever of them was taken.
pub fn given_everywhere<'a>(branches: &[&'a [Stmt]], exits: Exits) -> Given<'a> {
    let reached = branches.iter().filter(|lines| !ends(lines, exits));
    in_all(reached.map(|lines| given(lines, exits)))
}

/// The names that have a value after a line, on every way through it.
pub fn given_by<'a>(line: &'a Stmt, exits: Exits) -> Given<'a> {
    given(std::slice::from_ref(line), exits)
}

/// The names that all of these have.
fn in_all<'a>(mut ways: impl Iterator<Item = Given<'a>>) -> Given<'a> {
    let mut names = ways.next().unwrap_or_default();
    ways.for_each(|others| names.retain(|name, _| others.contains_key(name)));
    names
}

/// The names that these lines give a value for sure.
fn given<'a>(lines: &'a [Stmt], exits: Exits) -> Given<'a> {
    let mut names: Given = BTreeMap::new();

    for line in lines {
        let found = match &line.kind {
            // What a `with` holds ends with it.
            StmtKind::Assign { name, .. } if name.text.starts_with("with.") => Given::new(),
            StmtKind::Assign { name, .. } => Given::from([(name.text.as_str(), name.clone())]),
            StmtKind::Unpack { target, rest: _, value: _ } => {
                target.leaves().into_iter().filter_map(as_name).collect()
            }
            StmtKind::With { body, .. } | StmtKind::Together(body) => given(body, exits),

            StmtKind::If { branches, otherwise } if !otherwise.is_empty() => {
                let branches = branches.iter().map(|(_, body)| body.as_slice());
                let all: Vec<&[Stmt]> = branches.chain([otherwise.as_slice()]).collect();
                given_everywhere(&all, exits)
            }
            StmtKind::Match { arms, .. } => {
                let all: Vec<&[Stmt]> = arms.iter().map(|arm| arm.body.as_slice()).collect();
                given_everywhere(&all, exits)
            }

            StmtKind::Try { body, handlers, otherwise, finally } => {
                let through = (!ends(body, exits) && !ends(otherwise, exits)).then(|| {
                    let mut names = given(body, exits);
                    names.extend(given(otherwise, exits));
                    names
                });
                let caught = handlers.iter().filter(|one| !ends(&one.body, exits));
                let caught = caught.map(|one| given(&one.body, exits));

                let mut names = in_all(through.into_iter().chain(caught));
                names.extend(given(finally, exits));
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
fn ends(lines: &[Stmt], exits: Exits) -> bool {
    lines.iter().any(|line| match &line.kind {
        StmtKind::Return(_) | StmtKind::Raise { .. } | StmtKind::Break | StmtKind::Continue => true,
        StmtKind::Value(value) => exits(value),
        StmtKind::If { branches, otherwise } => {
            ends(otherwise, exits) && branches.iter().all(|(_, body)| ends(body, exits))
        }

        StmtKind::Match { arms, .. } => arms.iter().all(|arm| ends(&arm.body, exits)),
        StmtKind::With { body, .. } => ends(body, exits),
        StmtKind::Try { body, handlers, otherwise, finally } => {
            let is_through = ends(body, exits) || ends(otherwise, exits);
            ends(finally, exits) || is_through && handlers.iter().all(|one| ends(&one.body, exits))
        }
        _ => false,
    })
}
