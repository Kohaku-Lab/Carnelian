//! Going through a value and everything in it.

use std::collections::HashSet;

use crate::program::{Expr, ExprKind};

impl Expr {
    /// The values right inside this one.
    pub fn children(&self) -> Vec<&Expr> {
        match &self.kind {
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) => vec![],
            ExprKind::Text(_) | ExprKind::Local(_) | ExprKind::Broken => vec![],

            ExprKind::ToFloat(inner) | ExprKind::Negate(inner) | ExprKind::Len(inner) => {
                vec![inner]
            }
            ExprKind::Arithmetic { left, right, .. } => vec![left, right],
            ExprKind::Call { args, .. } | ExprKind::Make { args, .. } => args.iter().collect(),
            ExprKind::Field { of, .. } => vec![of],

            ExprKind::List(items) => items.iter().collect(),
            ExprKind::Index { of, at } => vec![of, at],
            ExprKind::Slice { of, from, to } => {
                let ends = from.iter().chain(to).map(|end| &**end);
                std::iter::once(&**of).chain(ends).collect()
            }

            ExprKind::Comprehension(one) => {
                let around = [&one.source, &one.element];
                around.into_iter().chain(&one.conditions).collect()
            }
            ExprKind::Sort(one) => {
                let key = one.key.iter().map(|key| &key.value);
                key.chain(&one.reverse).collect()
            }
        }
    }

    /// Calls `see` with this value and with every one in it.
    pub fn walk<'a>(&'a self, see: &mut impl FnMut(&'a Expr)) {
        see(self);
        for child in self.children() {
            child.walk(see);
        }
    }

    /// Every name in it: of values, of functions, and of the items of a comprehension or a key.
    pub fn names(&self) -> HashSet<&str> {
        let mut names = HashSet::new();

        self.walk(&mut |one| {
            names.extend(match &one.kind {
                ExprKind::Local(name) | ExprKind::Call { function: name, .. } => {
                    vec![name.as_str()]
                }

                ExprKind::Comprehension(one) => vec![one.name.as_str()],
                ExprKind::Sort(one) => {
                    let key = one.key.iter().map(|key| key.name.as_str());
                    key.chain([one.list.as_str()]).collect()
                }
                _ => vec![],
            });
        });

        names
    }

    /// The name of the value this one is a part of, or is.
    pub fn root(&self) -> Option<&str> {
        match &self.kind {
            ExprKind::Local(name) => Some(name),
            ExprKind::Field { of, .. }
            | ExprKind::Index { of, .. }
            | ExprKind::Slice { of, .. } => of.root(),
            _ => None,
        }
    }
}
