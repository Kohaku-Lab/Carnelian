//! Which lists can hold references instead of copies, and which names can be one.

mod copies;
mod looking;

use std::collections::HashSet;

use crate::lower::plan::uses::Uses;
use crate::lower::plan::views::copies::Copies;
use crate::lower::plan::views::looking::{all_stay, can_look};
pub use crate::lower::plan::views::looking::{can_borrow_hold, lent_roots};
use crate::program::{Expr, ExprKind, Function, Kept, Slot, Source, Stmt, StmtKind, VarId};
use crate::types::Type;

/// The lists of a function that need not hold values of their own.
#[derive(Default)]
pub struct Views {
    /// Those that hold references to what they are made from.
    pub all: HashSet<VarId>,
    /// Those among them whose items are pieces of a text.
    pub pieces: HashSet<VarId>,
    /// The variables with the texts of these pieces.
    pub texts: HashSet<VarId>,
    /// Those that are filled with what the function lends.
    pub gathered: HashSet<VarId>,
    /// The variables that only mean what the function was given, or a part of that.
    pub parts: HashSet<VarId>,
    /// The variables that are references to something that stays where it is.
    pub looks: HashSet<VarId>,
    /// Those that hold what these look at.
    pub seen: HashSet<VarId>,
}

impl Views {
    /// Finds them in a function.
    pub fn new(function: &Function, uses: &Uses) -> Self {
        let mut copies = Copies {
            vars: &function.vars,
            found: HashSet::new(),
            sorted: HashSet::new(),
            joined: HashSet::new(),
        };
        copies.block(&function.body);

        let kept = Kept::new(&function.vars, &function.body);
        let mut views = Self { parts: kept.names, ..Self::default() };
        find(&function.body, uses, &copies, &mut views);
        if let Some(lent) = function.lent.as_ref().filter(|lent| lent.is_list) {
            views.gather(function, kept.gathered, lent.is_open);
        }
        views
    }

    /// Notes the lists that a function fills with what it lends.
    fn gather(&mut self, function: &Function, gathered: HashSet<VarId>, is_open: bool) {
        self.gathered = gathered;

        for var in &self.gathered {
            let is_text =
                matches!(&function.vars[*var].ty, Type::List(item) if **item == Type::Str);
            if is_text && !is_open {
                self.pieces.insert(*var);
            }
            self.all.insert(*var);
        }
    }

    /// Notes the list `var`, which is made as `value`. Pieces are put in order as texts of their own.
    fn add(&mut self, var: VarId, value: &Expr, copies: &Copies) {
        if let Some((lent, _)) = value.lends() {
            let is_pieces =
                matches!(&value.ty, Type::List(item) if **item == Type::Str) && !lent.is_open;
            if !is_pieces && copies.joined.contains(&var) {
                return;
            }

            if is_pieces {
                self.pieces.insert(var);
            }
            self.all.insert(var);
            self.seen.extend(lent_roots(value).into_iter().flatten());
            return;
        }

        if let ExprKind::Sorted(sort) = &value.kind {
            self.add_sorted(var, sort, copies);
            return;
        }

        let holds_pieces = match &value.kind {
            ExprKind::Comprehension(made) => {
                let roots = made.each.source.values().into_iter().filter_map(Expr::root);
                roots.into_iter().any(|root| self.pieces.contains(&root))
            }
            _ => true,
        };
        if holds_pieces && copies.sorted.contains(&var)
            || !holds_pieces && copies.joined.contains(&var)
        {
            return;
        }

        self.all.insert(var);
        if holds_pieces {
            self.pieces.insert(var);
            self.texts.extend(value.cut_text().and_then(Expr::root));
        }
    }

    /// Notes a read-only `sorted(...)` list as borrowed references (`Vec<&str>` when joined).
    fn add_sorted(&mut self, var: VarId, sort: &crate::program::Sort, copies: &Copies) {
        let is_joined = copies.joined.contains(&var);
        let as_str = is_joined
            && sort.ty == Type::Str
            && sort.key.is_none()
            && !copies.sorted.contains(&var);
        if is_joined && !as_str {
            return;
        }
        if as_str {
            self.pieces.insert(var);
        }

        self.all.insert(var);
        if let Some(root) = sort_source(&sort.list, copies).and_then(Expr::root) {
            self.seen.insert(root);
        }
    }
}

/// Looks for such lists in these lines, from the first one on.
fn find(lines: &[Stmt], uses: &Uses, copies: &Copies, views: &mut Views) {
    for line in lines {
        if let StmtKind::Set { var, value, is_first: true } = &line.kind {
            let is_once = uses.assigned.get(var) == Some(&1) && !copies.found.contains(var);
            if is_once && can_refer(value, uses, copies, views) {
                views.add(*var, value, copies);
            }

            let is_kept = uses.assigned.get(var) == Some(&1) && !copies.vars[*var].changes;
            if is_kept && !views.parts.contains(var) && can_look(value, uses, copies, views) {
                views.looks.insert(*var);
                views.seen.extend(lent_roots(value).into_iter().flatten());
            }
        }
        line.blocks().into_iter().for_each(|block| find(block, uses, copies, views));
    }
}

/// Whether what `value` makes can hold references to what it is made from.
fn can_refer(value: &Expr, uses: &Uses, copies: &Copies, views: &Views) -> bool {
    if let (Some((lent, _)), Type::List(item)) = (value.lends(), &value.ty) {
        let is_known = lent.is_open || **item == Type::Str || !item.is_slice();
        return lent.is_list
            && is_known
            && !item.is_plain()
            && all_stay(value, uses, copies, views);
    }

    let stays = |root: VarId| {
        let is_once = uses.assigned.get(&root).is_none_or(|count| *count == 1);
        views.all.contains(&root) || is_once && !copies.vars[root].changes
    };
    if let Some(text) = value.cut_text() {
        return text.is_fixed() && !text.asks() && text.root().is_some_and(stays);
    }

    if let ExprKind::Sorted(sort) = &value.kind {
        let Some(of) = sort_source(&sort.list, copies) else {
            return false;
        };
        let root_stays = |root: VarId| {
            let is_once = uses.assigned.get(&root).is_none_or(|count| *count == 1);
            !views.all.contains(&root) && is_once && !copies.vars[root].changes
        };
        let is_const = matches!(of.kind, ExprKind::Const(_) | ExprKind::ClassConst { .. });
        return !sort.ty.is_plain() && (is_const || of.root().is_some_and(root_stays));
    }

    let ExprKind::Comprehension(made) = &value.kind else {
        return false;
    };
    let (Source::List(source), [item]) = (&made.each.source, made.each.items.as_slice()) else {
        return false;
    };

    if made.each.next.is_some() || !matches!(made.each.slots.as_slice(), [Slot::One(_)]) {
        return false;
    }

    // What could be `None` is taken out of an `Option`, and no reference to the item itself.
    let is_item =
        !made.element.asks() && made.element.is_place() && made.element.root() == Some(*item);
    let is_part = !made.element.ty.is_plain() && is_item;
    is_part && source.root().is_some_and(stays) && !copies.vars[*item].changes
}

/// The staying collection that `sorted(list, ...)` borrows from when lowered as references.
fn sort_source<'a>(list: &'a Expr, copies: &Copies) -> Option<&'a Expr> {
    if let ExprKind::Comprehension(made) = &list.kind {
        let is_id = made.each.next.is_none()
            && made.each.conditions.is_empty()
            && matches!(
                made.element.kind,
                ExprKind::Local(item) if made.each.items == [item] && !copies.vars[item].changes
            );

        if is_id {
            return match &made.each.source {
                Source::List(of) | Source::Set(of) | Source::Keys(of) | Source::Values(of) => {
                    Some(of)
                }
                _ => None,
            };
        }
    }
    Some(list)
}
