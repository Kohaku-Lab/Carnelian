//! Going through a value and everything in it.

use std::collections::HashSet;

use crate::program::{Expr, ExprKind, Rescue, VarId};

impl Expr {
    /// The values right inside this one.
    pub fn children(&self) -> Vec<&Expr> {
        match &self.kind {
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) => vec![],
            ExprKind::Text(_) | ExprKind::Local(_) | ExprKind::Broken => vec![],

            ExprKind::ToFloat(inner) | ExprKind::Negate(inner) => vec![inner],
            ExprKind::Truth(inner) | ExprKind::Not(inner) => vec![inner],
            ExprKind::Field { of, .. } => vec![of],

            ExprKind::Arithmetic { left, right, .. }
            | ExprKind::Logic { left, right, .. }
            | ExprKind::Compare { left, right, .. } => vec![left, right],
            ExprKind::Index { of, at } => vec![of, at],
            ExprKind::Contains { of, item } => vec![item, of],
            ExprKind::Hold { value, body, .. } => vec![value, body],
            ExprKind::Choice { condition, yes, no } => vec![condition, yes, no],

            ExprKind::Call { args, .. }
            | ExprKind::Make { args, .. }
            | ExprKind::Builtin { args, .. }
            | ExprKind::List(args) => args.iter().collect(),
            ExprKind::Method { of, args, .. } => std::iter::once(&**of).chain(args).collect(),

            ExprKind::Handled { call, how, .. } => {
                std::iter::once(&**call).chain(how.error()).collect()
            }
            ExprKind::Leave(how) => how.error().into_iter().collect(),

            _ => self.children_of_lists(),
        }
    }

    /// The values right inside one that works on a list.
    fn children_of_lists(&self) -> Vec<&Expr> {
        match &self.kind {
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
            _ => vec![],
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

    /// Whether working it out may do more than give a value, or take long.
    pub fn does_something(&self) -> bool {
        let mut found = false;

        self.walk(&mut |one| {
            found |= matches!(
                one.kind,
                ExprKind::Call { .. } | ExprKind::Handled { .. } | ExprKind::Sort(_)
            );
        });

        found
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

impl Rescue {
    /// The error that is made, if there is one.
    pub fn error(&self) -> Option<&Expr> {
        match self {
            Rescue::Other(error) => Some(error),
            Rescue::Pass | Rescue::Stop => None,
        }
    }
}
