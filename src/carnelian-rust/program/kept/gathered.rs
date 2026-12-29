//! New lists that are filled with what somebody else keeps, one after the other.

use crate::program::kept::Kept;
use crate::program::{Each, Expr, ExprKind, Role, Source, Stmt, StmtKind, VarId};
use crate::types::builtins::{Function, Method};
use crate::types::Type;

impl Kept<'_> {
    /// Finds these lists. One may be filled from another that came before it.
    pub fn gather(&mut self, body: &[Stmt]) {
        for var in 0..self.vars.len() {
            if self.begins_well(var) && self.fills(body, var) {
                self.gathered.insert(var);
            }
        }
    }

    /// Whether a name is one for a new list, which is all that it ever means.
    fn begins_well(&self, var: VarId) -> bool {
        let one = &self.vars[var];
        let is_ours = one.role == Role::Local;
        let is_list = matches!(&one.ty, Type::List(item) if !item.is_plain() && !matches!(**item, Type::Maybe(_)));

        let Some([value]) = self.values.get(&var).map(Vec::as_slice) else {
            return false;
        };
        is_ours && is_list && {
            let is_new = matches!(value.kind, ExprKind::List(_) | ExprKind::Comprehension(_))
                || value.lends().is_some_and(|(lent, _)| lent.is_list);
            is_new && self.not_items(value).is_none()
        }
    }

    /// Whether these lines put nothing else into the list `var`, and otherwise only look at it or return it.
    fn fills(&self, lines: &[Stmt], var: VarId) -> bool {
        lines.iter().all(|line| {
            let is_right = match &line.kind {
                StmtKind::Set { var: other, .. } if *other == var => true,
                StmtKind::Return(Some(value)) => is_once(value, var) && self.is_given(value, var),
                StmtKind::Value(value) => self.is_filled_by(value, var),

                StmtKind::For { each, .. } => self.goes_through(each, var),
                StmtKind::Put { place, value } => {
                    place.root() != Some(var) && self.looks(place, var) && self.looks(value, var)
                }
                StmtKind::Delete(place) => place.root() != Some(var) && self.looks(place, var),
                StmtKind::Swap { of, .. } if of.root() == Some(var) => false,
                _ => line.values().into_iter().all(|value| self.looks(value, var)),
            };
            is_right && line.blocks().into_iter().all(|block| self.fills(block, var))
        })
    }

    /// Whether a value that is returned is the list, or has nothing of it.
    fn is_given(&self, value: &Expr, var: VarId) -> bool {
        match &value.kind {
            ExprKind::Local(_) => true,
            ExprKind::Join { left, right } => self.is_given(left, var) && self.is_given(right, var),
            _ => self.looks(value, var),
        }
    }

    /// Whether a line that does something puts only into the list what somebody else keeps.
    fn is_filled_by(&self, value: &Expr, var: VarId) -> bool {
        let is_it = |of: &Expr| matches!(of.kind, ExprKind::Local(one) if one == var);

        match &value.kind {
            ExprKind::Method { method, of, args } if is_it(of) => {
                let is_right = match (method, args.as_slice()) {
                    (Method::Append, [one]) | (Method::Insert, [_, one]) => {
                        self.not_lent(one).is_none()
                    }
                    (Method::Extend, [more]) => self.not_items(more).is_none(),
                    (Method::Reverse | Method::Clear, _) => true,
                    _ => false,
                };
                is_right && args.iter().all(|arg| self.looks(arg, var))
            }

            // Texts are put in order as texts of their own.
            ExprKind::Sort(sort) if is_it(&sort.list) => {
                let key = sort.key.iter().map(|key| &key.value);
                !self.has_slices(var) && key.chain(&sort.reverse).all(|one| self.looks(one, var))
            }
            _ => self.looks(value, var),
        }
    }

    /// Whether a value only looks at the items of the list, where it says something of it.
    fn looks(&self, value: &Expr, var: VarId) -> bool {
        let is_it = |of: &Expr| matches!(of.kind, ExprKind::Local(one) if one == var);
        let all = |values: Vec<&Expr>| values.into_iter().all(|one| self.looks(one, var));

        match &value.kind {
            ExprKind::Local(one) => *one != var,
            ExprKind::Truth(of) if is_it(of) => true,
            ExprKind::Builtin { function: Function::Len, args } if is_it(&args[0]) => true,
            ExprKind::Index { of, at } if is_it(of) => !self.has_parts(var) && self.looks(at, var),

            // Nobody knows when a function that is a value runs.
            ExprKind::Closure(one) => !mentions(&one.body, var) && all(value.children()),

            ExprKind::Comprehension(one) | ExprKind::SetComprehension(one) => {
                self.goes_through(&one.each, var) && self.looks(&one.element, var)
            }
            ExprKind::DictComprehension(one) => {
                self.goes_through(&one.each, var) && all(vec![&one.key, &one.value])
            }
            ExprKind::Test(one) => {
                self.goes_through(&one.each, var) && self.looks(&one.condition, var)
            }
            _ => all(value.children()),
        }
    }

    /// Whether going through something changes nothing in the items of the list.
    fn goes_through(&self, each: &Each, var: VarId) -> bool {
        let is_it = matches!(&each.source, Source::List(of) if matches!(of.kind, ExprKind::Local(one) if one == var));
        let is_quiet = each.items.iter().all(|item| !self.vars[*item].changes);

        let conditions = each.conditions.iter().all(|one| self.looks(one, var));
        let source = match is_it {
            true => is_quiet && !self.has_parts(var),
            false => each.source.values().into_iter().all(|one| self.looks(one, var)),
        };
        let others = each.next.as_ref().is_none_or(|next| self.goes_through(next, var));
        source && conditions && others
    }

    /// Whether Rust would hold the items of a list as a part of a text or of a list.
    fn has_slices(&self, var: VarId) -> bool {
        matches!(&self.vars[var].ty, Type::List(item) if item.is_slice())
    }

    /// The same for all but texts.
    fn has_parts(&self, var: VarId) -> bool {
        self.has_slices(var)
            && !matches!(&self.vars[var].ty, Type::List(item) if **item == Type::Str)
    }
}

/// Whether a value says a variable once at most, so that it can be given away there.
fn is_once(value: &Expr, var: VarId) -> bool {
    let mut count = 0;
    value.walk(&mut |one| {
        count += usize::from(matches!(one.kind, ExprKind::Local(other) if other == var));
    });
    count <= 1
}

/// Whether these lines say anything of a variable.
fn mentions(lines: &[Stmt], var: VarId) -> bool {
    lines.iter().any(|line| {
        let is_said = line.values().into_iter().any(|value| value.vars().contains(&var));
        is_said || line.blocks().into_iter().any(|block| mentions(block, var))
    })
}
