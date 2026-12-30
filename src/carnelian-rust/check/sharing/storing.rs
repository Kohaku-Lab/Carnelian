//! Values that get a place, and values that a function gives.

use crate::check::checker::{Checker, View};
use crate::check::flow::canonical_place;
use crate::check::sharing::objects::CALL;
use crate::check::sharing::{Node, Nodes, Site, Step};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, ExprKind, Mode, Role, VarId};
use crate::source::Span;
use crate::types::builtins::Method;
use crate::types::Type;

impl Checker {
    /// Notes that a variable gets a value.
    pub fn land(&mut self, var: VarId, value: &Expr) {
        if !self.by_steps {
            self.state.heap.vars[var] = self.nodes(value);
        }
    }

    /// Notes that `value` is one step inside of `into` from now on.
    pub fn store(&mut self, into: &Expr, step: &Step, value: &Expr) {
        if is_strict_descendant(into, step, value) {
            return;
        }
        let parts = self.nodes(value);
        self.store_nodes(into, step, &parts, &Nodes::new(), value.span);
    }

    /// Notes that everything in `list` is in the list `into` from now on.
    pub fn store_items(&mut self, into: &Expr, list: &Expr) {
        let from = self.nodes(list);
        let parts = self.state.heap.step(&from, &Step::Item);
        let mut often = self.state.heap.often_in(&from);
        often.extend(self.state.heap.repeat(&from));
        self.store_nodes(into, &Step::Item, &parts, &often, list.span);
    }

    /// Notes that every key of `dict` is a key of `into` from now on.
    pub fn store_keys(&mut self, into: &Expr, dict: &Expr) {
        let from = self.nodes(dict);
        let keys = self.state.heap.step(&from, &Step::Key);
        self.store_nodes(into, &Step::Key, &keys, &Nodes::new(), dict.span);
    }

    /// The fresh row at `rows[-1]`, or all rows the index might denote.
    pub(super) fn index_nodes(&mut self, rows: &Expr, span: Span) -> Nodes {
        if let Some(last) = self.state.heap.results.get(&Site::last(span)) {
            return last.clone();
        }
        let nodes = self.nodes(rows);
        self.state.heap.step(&nodes, &Step::Item)
    }

    /// A `clear()` statement releases every key and item of one known collection.
    pub fn forget_cleared(&mut self, value: &Expr) {
        let ExprKind::Method { method: Method::Clear, of, .. } = &value.kind else { return };
        let targets = self.nodes(of);
        let heap = &mut self.state.heap;
        if let (1, Some(node)) = (targets.len(), targets.first()) {
            if heap.is_one(node) {
                heap.clear(node, &Step::Item);
                heap.clear(node, &Step::Key);
                heap.repeating.remove(node);
            }
        }
    }

    /// Takes an item out of a list, set, or dict in the call at `span`.
    pub fn take_out(&mut self, of: &Expr, fallback: Option<&Expr>, span: Span) {
        let lists = self.nodes(of);
        let extra = fallback.map(|one| self.nodes(one)).unwrap_or_default();
        let heap = &mut self.state.heap;
        let items = heap.step(&lists, &Step::Item);
        let mut taken = heap.focus(&items, Site::new(span, Site::FOCUS));

        // It is gone from there, unless it may be there twice, or was in another list.
        let is_alone = heap.reach(&taken).is_disjoint(&heap.twice);
        if let (1, true, Some(list)) = (lists.len(), is_alone, lists.first()) {
            if heap.is_one(list) {
                if let Some(items) =
                    heap.inside.get_mut(list).and_then(|steps| steps.get_mut(&Step::Item))
                {
                    items.retain(|one| !taken.contains(one));
                }
            }
        }

        taken.extend(extra);
        heap.results.insert(Site::new(span, CALL), taken);
    }

    /// Takes a `(key, value)` entry out of a dict in the call at `span`.
    pub fn take_entry(&mut self, of: &Expr, ty: &Type, span: Span) {
        let dicts = self.nodes(of);
        let heap = &mut self.state.heap;
        let keys = heap.step(&dicts, &Step::Key);
        let values = heap.step(&dicts, &Step::Item);
        let key = heap.focus(&keys, Site::new(span, Site::FOCUS));
        let value = heap.focus(&values, Site::new(span, Site::FOCUS + 1));

        let site = Site::new(span, CALL);
        let node = Node::made(site, ty.clone());
        let parts = vec![(Step::Field("0".to_owned()), key), (Step::Field("1".to_owned()), value)];
        self.fill_new(&node, parts);
        self.state.heap.results.insert(site, Nodes::from([node]));
    }

    /// Puts nodes one step inside of `into`. Those in `often` come more than once.
    fn store_nodes(&mut self, into: &Expr, step: &Step, parts: &Nodes, often: &Nodes, span: Span) {
        let targets = self.nodes(into);
        if self.by_steps || parts.is_empty() || targets.is_empty() {
            return;
        }

        let heap = &mut self.state.heap;
        if !heap.reach(parts).is_disjoint(&targets) {
            let message = "this would put something into itself";
            self.found.push(copy(Diagnostic::new(Kind::Type, span, message)));
            return;
        }

        // A field of one object holds only what it got last.
        if let (Step::Field(_), 1, Some(only)) = (step, targets.len(), targets.first()) {
            if heap.is_one(only) {
                heap.clear(only, step);
            }
        }

        self.joins(&targets, parts);
        let heap = &mut self.state.heap;
        for target in &targets {
            heap.add(target, step, parts);
            heap.often.extend(often.iter().map(|one| (target.clone(), step.clone(), one.clone())));
        }
        self.lent_apart(&targets, parts, span);
    }

    /// Notes that `parts` come into every tree that has one of `targets`. What is in the same tree
    /// already is there twice then.
    pub fn joins(&mut self, targets: &Nodes, parts: &Nodes) {
        let heap = &mut self.state.heap;
        let trees = heap.vars.iter().chain(&heap.sources);
        let trees = trees.filter(|roots| !heap.reach(roots).is_disjoint(targets));

        let trees: Vec<Nodes> = trees.cloned().collect();
        trees.iter().for_each(|roots| heap.overlap(roots, parts));
    }

    /// The variables for what the caller lent to be changed.
    pub fn lent(&self) -> Vec<VarId> {
        (0..self.vars.len()).filter(|var| self.is_lent(*var)).collect()
    }

    /// Whether the caller lent a variable to be changed.
    pub fn is_lent(&self, var: VarId) -> bool {
        matches!(self.vars[var].role, Role::Param(Mode::Mutable) | Role::Me(Mode::Mutable))
    }

    /// Checks what the caller can count on, after `parts` were put into `targets`.
    pub fn lent_apart(&mut self, targets: &Nodes, parts: &Nodes, span: Span) {
        let heap = &self.state.heap;
        let lent: Vec<(VarId, Nodes)> =
            self.lent().into_iter().map(|var| (var, heap.reach(&heap.vars[var]))).collect();
        let stored = heap.reach(parts);
        let mut wrong = None;

        for (var, tree) in lent.iter().filter(|(_, tree)| !tree.is_disjoint(targets)) {
            let is_new = |node: &&Node| node.param().is_none();
            let mut others = lent.iter().filter(|(other, _)| other != var);
            let is_shared =
                others.any(|(_, other)| other.intersection(tree).any(|one| is_new(&one)));

            if is_shared || !heap.doubled(&heap.vars[*var]).is_empty() {
                let name = &self.vars[*var].name;
                wrong =
                    Some(format!("`{name}` may have this already, and the caller could not know"));
            }
            if stored.iter().any(|node| node.param().is_some()) {
                self.storing.insert(self.at.clone());
                wrong = wrong.or_else(|| self.shared_default(&stored));
            }
        }

        if let Some(name) = self.of_whole_file(&stored).filter(|_| {
            let heap = &self.state.heap;
            self.lent().iter().any(|var| !heap.reach(&heap.vars[*var]).is_disjoint(targets))
        }) {
            wrong = Some(format!("this is also `{name}`, and the caller could change it"));
        }
        if let Some(message) = wrong {
            self.found.push(copy(Diagnostic::new(Kind::Type, span, message)));
        }
    }

    /// Checks what a function gives, and notes whether that has something it was given.
    pub fn give(&mut self, value: &Expr) {
        if self.by_steps {
            return;
        }
        if let Some(first) = self.sealed {
            return self.give_new(value, first);
        }
        let nodes = self.nodes(value);
        let heap = &self.state.heap;
        let tree = heap.reach(&nodes);
        let mut wrong = None;

        for var in self.lent() {
            let mut both = heap.reach(&heap.vars[var]).into_iter().filter(|one| tree.contains(one));
            if both.any(|node| node.param().is_none()) {
                let name = &self.vars[var].name;
                let message = format!("this is also in `{name}`, and the caller could not know");
                wrong = Some(message);
            }
        }

        // Nothing is copied into a list of views, and who calls is told.
        let is_doubled = !heap.doubled(&nodes).is_empty();
        if is_doubled && matches!(self.view, View::Items { .. }) {
            self.doubling.insert(self.at.clone());
        } else if is_doubled {
            let message = "this may hold the same value twice, and the caller could not know";
            wrong = Some(message.to_owned());
        }

        if let Some(name) = self.of_whole_file(&tree) {
            wrong = Some(format!("this is also `{name}`, and the caller could change it"));
        }
        if tree.iter().any(|node| node.param().is_some()) {
            wrong = wrong.or_else(|| self.shared_default(&tree));
            self.keeping.insert(self.at.clone());
        }

        if nodes.iter().any(|node| node.param().is_some()) {
            self.returning.insert(self.at.clone());
        }
        if let Some(message) = wrong {
            self.found.push(copy(Diagnostic::new(Kind::Type, value.span, message)));
        }
    }

    /// Checks that a function which is a value gives something new. Whoever calls it does not know what it
    /// looks at. `first` is its first variable.
    pub fn give_new(&mut self, value: &Expr, first: usize) {
        let nodes = self.nodes(value);
        let heap = &self.state.heap;
        let around: Nodes = heap.vars[..first].iter().flat_map(|roots| heap.reach(roots)).collect();

        let tree = heap.reach(&nodes);
        let is_old = |node: &Node| node.param().is_some() || around.contains(node);
        let is_shared = tree.iter().any(is_old) || self.of_whole_file(&tree).is_some();
        if is_shared || !self.state.heap.doubled(&nodes).is_empty() {
            let message = "a function that is given to others gives something new each time";
            self.found.push(copy(Diagnostic::new(Kind::Type, value.span, message)));
        }
    }

    /// Only a named constant in a default is shared across calls.
    fn shared_default(&self, nodes: &Nodes) -> Option<String> {
        let (class, name) = &self.at;
        let head = match class {
            Some(class) => self.methods.get(&(class.clone(), name.clone())),
            None => self.heads.get(name),
        }?;

        let vars = nodes.iter().filter_map(Node::param);
        let mut names = vars.map(|var| &self.vars[var].name);
        let name = names.find(|name| {
            let mut params = head.params.iter().filter(|param| param.name == **name);
            params.any(|param| param.default.as_ref().is_some_and(|one| has_constant(&one.value)))
        })?;
        Some(format!("all calls that do not give `{name}` would share this"))
    }
}

/// Whether any part of the default refers to a constant that could be changed.
fn has_constant(value: &Expr) -> bool {
    if matches!(value.kind, ExprKind::Const(_) | ExprKind::ClassConst { .. }) {
        return value.ty.can_change();
    }
    value.children().into_iter().any(has_constant)
}

/// Whether `value` is a strict subtree of `into.step` (e.g. `self.next.next` stored into `self.next`).
fn is_strict_descendant(into: &Expr, step: &Step, value: &Expr) -> bool {
    let Step::Field(field) = step else { return false };
    let (Some(mut base), Some(val)) = (canonical_place(into), canonical_place(value)) else {
        return false;
    };
    base.fields.push(field.clone());
    val.var == base.var
        && val.fields.len() > base.fields.len()
        && val.fields.starts_with(&base.fields)
}

/// The repair for a value that must not be the same as another.
pub fn copy(wrong: Diagnostic) -> Diagnostic {
    wrong.or("put in a value of its own", "clone(...)")
}
