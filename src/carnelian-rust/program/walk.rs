//! Going through a value and everything in it.

use std::collections::HashSet;

use crate::program::{Expr, ExprKind, VarId};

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
            ExprKind::Hold { value, body, .. } => vec![value, body],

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
                std::iter::once(&one.list).chain(key).chain(&one.reverse).collect()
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

    /// The variables that are named in it, those of its own items among them.
    pub fn vars(&self) -> HashSet<VarId> {
        let mut vars = HashSet::new();

        self.walk(&mut |one| match &one.kind {
            ExprKind::Local(var) | ExprKind::Hold { var, .. } => {
                vars.insert(*var);
            }
            ExprKind::Comprehension(one) => {
                vars.insert(one.item);
            }
            ExprKind::Sort(one) => vars.extend(one.key.as_ref().map(|key| key.item)),
            _ => {}
        });

        vars
    }

    /// The functions that are called in it.
    pub fn functions(&self) -> HashSet<&str> {
        let mut functions = HashSet::new();

        self.walk(&mut |one| {
            if let ExprKind::Call { function, .. } = &one.kind {
                functions.insert(function.as_str());
            }
        });

        functions
    }

    /// The variable that holds this value, or that this value is a part of.
    pub fn root(&self) -> Option<VarId> {
        match &self.kind {
            ExprKind::Local(var) => Some(*var),
            ExprKind::Field { of, .. }
            | ExprKind::Index { of, .. }
            | ExprKind::Slice { of, .. } => of.root(),
            _ => None,
        }
    }

    /// Whether this is a variable or a field of one, which stays where it is.
    pub fn is_place(&self) -> bool {
        match &self.kind {
            ExprKind::Local(_) => true,
            ExprKind::Field { of, .. } => of.is_place(),
            _ => false,
        }
    }
}
