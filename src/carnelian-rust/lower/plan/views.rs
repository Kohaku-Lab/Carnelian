//! Which lists can hold references instead of copies.

use std::collections::HashSet;

use crate::lower::plan::uses::Uses;
use crate::program::{
    Each, Expr, ExprKind, Function, Slot, Source, Stmt, StmtKind, VarId, Variable,
};
use crate::types::builtins::Function as Builtin;

/// The lists of a function that need not hold values of their own.
#[derive(Default)]
pub struct Views {
    /// Those that hold references to what they are made from.
    pub all: HashSet<VarId>,
    /// Those among them whose items are pieces of a text.
    pub pieces: HashSet<VarId>,
    /// The variables with the texts of these pieces.
    pub texts: HashSet<VarId>,
}

impl Views {
    /// Finds them in a function.
    pub fn new(function: &Function, uses: &Uses) -> Self {
        let mut copies =
            Copies { vars: &function.vars, found: HashSet::new(), sorted: HashSet::new() };
        copies.block(&function.body);

        let mut views = Self::default();
        find(&function.body, uses, &copies, &mut views);
        views
    }

    /// Notes the list `var`, which is made as `value`. Pieces are put in order as texts of their own.
    fn add(&mut self, var: VarId, value: &Expr, copies: &Copies) {
        let holds_pieces = match &value.kind {
            ExprKind::Comprehension(made) => {
                let roots = made.each.source.values().into_iter().filter_map(Expr::root);
                roots.into_iter().any(|root| self.pieces.contains(&root))
            }
            _ => true,
        };
        if holds_pieces && copies.sorted.contains(&var) {
            return;
        }

        self.all.insert(var);
        if holds_pieces {
            self.pieces.insert(var);
            self.texts.extend(value.cut_text().and_then(Expr::root));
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
        }
        line.blocks().into_iter().for_each(|block| find(block, uses, copies, views));
    }
}

/// Whether what `value` makes can hold references to what it is made from.
fn can_refer(value: &Expr, uses: &Uses, copies: &Copies, views: &Views) -> bool {
    let stays = |root: VarId| {
        let is_once = uses.assigned.get(&root).is_none_or(|count| *count == 1);
        views.all.contains(&root) || is_once && !copies.vars[root].changes
    };
    if let Some(text) = value.cut_text() {
        return text.is_fixed() && !text.asks() && text.root().is_some_and(stays);
    }

    let ExprKind::Comprehension(made) = &value.kind else {
        return false;
    };
    let (Source::List(source), [item]) = (&made.each.source, made.each.items.as_slice()) else {
        return false;
    };

    if !matches!(made.each.slots.as_slice(), [Slot::One(_)]) {
        return false;
    }

    // What could be `None` is taken out of an `Option`, and no reference to the item itself.
    let is_item =
        !made.element.asks() && made.element.is_place() && made.element.root() == Some(*item);
    let is_part = !made.element.ty.is_plain() && is_item;
    is_part && source.root().is_some_and(stays) && !copies.vars[*item].changes
}

/// The variables whose value is needed as a whole.
struct Copies<'a> {
    vars: &'a [Variable],
    found: HashSet<VarId>,
    /// The lists that are put in order.
    sorted: HashSet<VarId>,
}

impl Copies<'_> {
    /// Collects them from these lines and the blocks below them.
    fn block(&mut self, lines: &[Stmt]) {
        for line in lines {
            if let StmtKind::Put { place, .. } | StmtKind::Delete(place) = &line.kind {
                self.found.extend(place.root());
            }
            match &line.kind {
                StmtKind::For { each, .. } => self.each(each),
                StmtKind::Swap { of, .. } => self.found.extend(of.root()),
                _ => line.values().into_iter().for_each(|value| self.value(value, false)),
            }
            line.blocks().into_iter().for_each(|block| self.block(block));
        }
    }

    /// Collects them from what is gone through. A list whose items change has its own.
    fn each(&mut self, each: &Each) {
        let sources = each.source.values();
        if each.items.iter().any(|item| self.vars[*item].changes) {
            self.found.extend(sources.iter().filter_map(|source| source.root()));
        }

        sources.into_iter().for_each(|source| self.value(source, true));
        each.conditions.iter().for_each(|condition| self.value(condition, false));
    }

    /// Collects them from a value. `is_read` says that what is around it only looks at its items.
    fn value(&mut self, value: &Expr, is_read: bool) {
        // Only an order can change where there are references. The items cannot.
        if !matches!(value.kind, ExprKind::Sort(_)) {
            self.found.extend(value.changed().and_then(Expr::root));
        }

        match &value.kind {
            ExprKind::Local(var) => {
                if !is_read {
                    self.found.insert(*var);
                }
            }

            ExprKind::Truth(of) => self.value(of, true),
            ExprKind::Builtin { function: Builtin::Len, args } => self.value(&args[0], true),
            ExprKind::Index { of, at } => {
                self.value(of, true);
                self.value(at, false);
            }
            ExprKind::Slice { of, from, to } => {
                self.value(of, is_read);
                from.iter().chain(to).for_each(|end| self.value(end, false));
            }

            ExprKind::Comprehension(one) | ExprKind::SetComprehension(one) => {
                self.each(&one.each);
                self.value(&one.element, false);
            }

            ExprKind::DictComprehension(one) => {
                self.each(&one.each);
                self.value(&one.key, false);
                self.value(&one.value, false);
            }
            ExprKind::Test(one) => {
                self.each(&one.each);
                self.value(&one.condition, false);
            }

            ExprKind::Sort(one) => {
                self.sorted.extend(one.list.root());
                self.value(&one.list, true);
                let key = one.key.iter().map(|key| &key.value);
                key.chain(&one.reverse).for_each(|inner| self.value(inner, false));
            }
            _ => value.children().into_iter().for_each(|child| self.value(child, false)),
        }
    }
}
