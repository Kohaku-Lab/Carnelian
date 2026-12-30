//! Whether something may be changed where it is.

use crate::check::checker::Checker;
use crate::check::sharing::objects::CONST;
use crate::check::sharing::{Node, Nodes, Site};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Const, Expr, Mode, Role, VarId};
use crate::source::Span;
use crate::types::Type;

/// What happens to a place.
#[derive(Clone, Copy, PartialEq)]
pub enum Change {
    /// Something is added, taken out or put in another order, or a part gets another value.
    Itself,
    /// A collection loses an item.
    Removal,
    /// The key of a dict entry being written, and whether it must already exist.
    Entry { key: Option<VarId>, exists: bool },
}

impl Checker {
    /// Notes a change of `place`, and says so when something else would change too. `written` is how
    /// the program says that place.
    pub fn change(&mut self, place: &Expr, how: Change, written: &str, span: Span) {
        let Some(root) = place.root() else {
            return;
        };
        if self.by_steps {
            self.is_not_shown_only(place, span);
            return self.changes(root);
        }

        let changed = self.nodes(place);
        self.changed(place, root, &changed, how, written, span);
    }

    /// Notes that the function at hand may change everything in what it is lent. Nobody knows what its
    /// Rust does.
    pub fn changes_all_that_is_lent(&mut self) {
        let lent = self.lent().into_iter().map(|var| self.vars[var].ty.clone());
        let mut open: Vec<Type> = lent.collect();

        while let Some(ty) = open.pop() {
            let ty = ty.bare().clone();
            if !ty.can_change() || !self.changing.insert((self.at.clone(), ty.clone())) {
                continue;
            }

            open.extend(self.steps_of(&ty).into_iter().map(|(_, ty)| ty));
        }
    }

    /// Notes what the function `key` changes in `place`, which it was lent.
    pub fn change_by_call(
        &mut self,
        key: &(Option<String>, String),
        place: &Expr,
        written: &str,
        span: Span,
    ) {
        let Some(root) = place.root() else {
            return;
        };

        if self.by_steps {
            self.is_not_shown_only(place, span);
            self.invalidate_under(place, &Nodes::new());
            return self.changes(root);
        }

        // Of an object whose type is open nobody knows what is in it.
        let lent = self.nodes(place);
        let mut changed = self.state.heap.reach(&lent);
        let types = self.changed_types(key);
        changed.retain(|node| self.may_be_changed(&types, node.ty()));

        if changed.is_empty() {
            let top = *self.above(root).last().unwrap();
            if matches!(self.vars[top].role, Role::Param(Mode::Read) | Role::Me(Mode::Read)) {
                self.read_only_argument(top, place, written, span);
                return;
            }
        }

        if changed.iter().any(|node| node.param().is_some_and(|var| self.is_lent(var))) {
            self.changing.extend(types.into_iter().map(|ty| (self.at.clone(), ty)));
        }
        self.changed(place, root, &changed, Change::Itself, written, span);
        self.invalidate_under(place, &changed);
    }

    /// Notes that these objects change, which are in `place`, a part of `root`.
    fn changed(
        &mut self,
        place: &Expr,
        root: VarId,
        changed: &Nodes,
        how: Change,
        written: &str,
        span: Span,
    ) {
        self.is_not_shown_only(place, span);
        self.can_change_now(root, written, span);

        let is_lent = |node: &&Node| node.param().is_some_and(|var| self.is_lent(var));
        let types: Vec<Type> =
            changed.iter().filter(is_lent).map(|node| self.seen_type(node, place)).collect();
        self.changing.extend(types.into_iter().map(|ty| (self.at.clone(), ty)));

        if let Some(witness) = self.witness(root, changed) {
            self.not_alone(&witness, root, place, written, span);
        } else if let Some(wrong) = self.gone_through(root, changed, how, written, span) {
            self.found.push(wrong);
        } else if self.is_a_key(root, changed) {
            let message =
                format!("`{written}` is a key, and nobody finds it there when it changes");
            let wrong = Diagnostic::new(Kind::Type, span, message);
            let write = format!("own = clone({written})");
            self.found.push(wrong.or("change one of your own", write));
        }

        self.replaced(place, false);
        self.changes(root);
        self.nobody_looks(root, span);
    }

    /// The type of an object that changes at `place`. One out of an object whose type is open has the type
    /// that the place has.
    fn seen_type(&self, node: &Node, place: &Expr) -> Type {
        let ty = if node.is_hidden() { &place.ty } else { node.ty() };
        ty.bare().clone()
    }

    /// The name of a value of the whole file that has one of these objects.
    pub fn of_whole_file(&self, nodes: &Nodes) -> Option<String> {
        let heap = &self.state.heap;
        let is_it = |one: &&Const| {
            let node = Node::made(Site::new(one.span, CONST), one.value.ty.clone());
            let tree = heap.reach(&Nodes::from([node]));
            tree.iter().any(|node| nodes.contains(node))
        };
        let changing = self.consts.values().filter(|one| one.value.ty.can_change());
        changing.filter(is_it).map(|one| one.name.clone()).min()
    }

    /// Whether somebody may look at a variable on this line or later.
    pub fn looks_later(&self, var: VarId) -> bool {
        let variable = &self.vars[var];
        let is_waiting = variable.role == Role::Waiting && variable.site >= self.line;
        is_waiting || self.is_lent(var) || self.is_live(var)
    }

    /// A variable, and the ones that it is an item of.
    pub fn above(&self, var: VarId) -> Vec<VarId> {
        let mut all = vec![var];
        let mut here = var;
        while let Some(from) = self.vars[here].from.as_ref().and_then(Expr::root) {
            all.push(from);
            here = from;
        }
        all
    }

    /// Which of the things that loops go through an item comes from.
    pub fn source_of(&self, var: VarId) -> Option<usize> {
        let mut from = self.loops.iter().flat_map(|around| &around.from);
        from.find(|(item, _)| *item == var).map(|(_, at)| *at)
    }

    /// Notes that a variable changes, and what it is an item of.
    fn changes(&mut self, var: VarId) {
        for one in self.above(var) {
            self.vars[one].changes = true;
        }
    }
}
