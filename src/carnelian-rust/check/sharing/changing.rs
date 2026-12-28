//! Whether something may be changed where it is.

use crate::check::checker::Checker;
use crate::check::flow::Loop;
use crate::check::sharing::{Node, Nodes, Step};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, Mode, Role, VarId};
use crate::source::Span;
use crate::types::Type;

/// What happens to a place.
#[derive(Clone, Copy, PartialEq)]
pub enum Change {
    /// Something is added, taken out or put in another order, or a part gets another value.
    Itself,
    /// An entry of a dict gets another value.
    Entry,
}

/// Who else would see a change.
enum Witness {
    Caller,
    Var(VarId),
    /// The same variable, or what it is an item of, which has it in two places.
    Itself(VarId),
}

impl Checker {
    /// Notes a change of `place`, and says so when something else would change too. `written` is how
    /// the program says that place.
    pub fn change(&mut self, place: &Expr, how: Change, written: &str, span: Span) {
        let Some(root) = place.root() else {
            return;
        };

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

            match ty {
                Type::List(item) => open.push(*item),
                Type::Dict(_, value) => open.push(*value),
                Type::Class(name) => {
                    let fields = self.heads.get(&name).map(|head| &head.params);
                    open.extend(fields.into_iter().flatten().map(|field| field.ty.clone()));
                }
                _ => {}
            }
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

        let lent = self.nodes(place);
        let mut changed = self.state.heap.reach(&lent);
        changed.retain(|node| self.changing.contains(&(key.clone(), node.ty().clone())));
        self.changed(place, root, &changed, Change::Itself, written, span);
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
        let is_lent = |node: &&Node| node.param().is_some_and(|var| self.is_lent(var));
        let types: Vec<Type> =
            changed.iter().filter(is_lent).map(|node| node.ty().clone()).collect();
        self.changing.extend(types.into_iter().map(|ty| (self.at.clone(), ty)));

        if let Some(witness) = self.witness(root, changed) {
            self.not_alone(&witness, root, place, written, span);
        } else if let Some(wrong) = self.gone_through(root, changed, how, written, span) {
            self.found.push(wrong);
        }

        self.replaced(place, false);
        self.changes(root);
    }

    /// Somebody who may look at one of these objects later. They change where `var` has them.
    fn witness(&self, var: VarId, changed: &Nodes) -> Option<Witness> {
        let heap = &self.state.heap;
        if !heap.caller.is_disjoint(changed) {
            return Some(Witness::Caller);
        }

        // An item that changes is changed in what it comes from.
        let above = self.above(var);
        let looks = |other: &VarId| {
            !above.contains(other)
                && self.looks_later(*other)
                && !heap.reach(&heap.vars[*other]).is_disjoint(changed)
        };
        if let Some(other) = (0..self.vars.len()).find(looks) {
            return Some(Witness::Var(other));
        }

        above.into_iter().find_map(|owner| {
            let source = self.source_of(owner).map(|at| &heap.sources[at]);
            let mut trees = [Some(&heap.vars[owner]), source].into_iter().flatten();
            trees.any(|roots| heap.is_doubled(roots, changed)).then_some(Witness::Itself(owner))
        })
    }

    /// Whether somebody may look at a variable on this line or later.
    fn looks_later(&self, var: VarId) -> bool {
        let variable = &self.vars[var];
        let is_waiting = variable.role == Role::Waiting && variable.site >= self.line;
        is_waiting || self.is_lent(var) || self.is_live(var)
    }

    /// A variable, and the ones that it is an item of.
    fn above(&self, var: VarId) -> Vec<VarId> {
        let mut all = vec![var];
        let mut here = var;
        while let Some(from) = self.vars[here].from.as_ref().and_then(Expr::root) {
            all.push(from);
            here = from;
        }
        all
    }

    /// Which of the things that loops go through an item comes from.
    fn source_of(&self, var: VarId) -> Option<usize> {
        let mut from = self.loops.iter().flat_map(|around| &around.from);
        from.find(|(item, _)| *item == var).map(|(_, at)| *at)
    }

    /// Says who would see the change.
    fn not_alone(
        &mut self,
        witness: &Witness,
        root: VarId,
        place: &Expr,
        written: &str,
        span: Span,
    ) {
        let heap = &self.state.heap;
        let top = self.above(root).last().copied().unwrap_or(root);

        let message = match witness {
            Witness::Caller => {
                let is_whole = !heap.caller.is_disjoint(&heap.vars[top]);
                let how = if is_whole { "belongs" } else { "holds something that belongs" };
                let name = &self.vars[top].name;
                format!("`{name}` {how} to the caller, who would see the change")
            }

            Witness::Var(other) => {
                let name = &self.vars[root].name;
                format!("`{name}` {}, and both would change", self.common(root, *other))
            }
            Witness::Itself(owner) => {
                let name = &self.vars[*owner].name;
                format!("`{name}` holds the same value twice, and both would change")
            }
        };
        let mut wrong = Diagnostic::new(Kind::Type, span, message);

        // A parameter can say that it is changed. Everything else can be copied.
        let variable = &self.vars[top];
        let word = match variable.role {
            Role::Me(Mode::Read) => Some("mutable self".to_owned()),
            Role::Param(_) => Some(format!("mutable {}: {}", variable.name, variable.ty)),
            _ => None,
        };
        if let (Witness::Caller, Some(word)) = (witness, word) {
            wrong = wrong.or("say so in the first line", word);
        }

        let is_flat = matches!(&place.ty, Type::List(item) if !item.can_change());
        let write = match is_flat {
            true => format!("own = [one for one in {written}]"),
            false => format!("own = clone({written})"),
        };
        if let Witness::Var(other) = witness {
            let name = &self.vars[*other].name;
            let means = format!("give `{name}` a value of its own before");
            wrong = wrong.or(&means, format!("{name} = clone({name})"));
        }
        self.found.push(wrong.or("change one of your own", write));
    }

    /// The words for what two variables have in common, behind the name of the first.
    fn common(&self, var: VarId, other: VarId) -> String {
        let (heap, name) = (&self.state.heap, &self.vars[other].name);
        let (mine, others) = (&heap.vars[var], &heap.vars[other]);
        let below = heap.reach(others);

        if !mine.is_disjoint(others) {
            format!("is also `{name}`")
        } else if !mine.is_disjoint(&below) {
            format!("is also in `{name}`")
        } else if !heap.reach(mine).is_disjoint(others) {
            format!("holds something that is also `{name}`")
        } else {
            format!("holds something that is also in `{name}`")
        }
    }

    /// What is wrong when a loop around goes through something that changes.
    fn gone_through(
        &self,
        root: VarId,
        changed: &Nodes,
        how: Change,
        written: &str,
        span: Span,
    ) -> Option<Diagnostic> {
        let message = format!("this changes `{written}` while a loop goes through it");
        let wrong = Diagnostic::new(Kind::Type, span, message);

        for around in &self.loops {
            for (at, gone) in around.places.iter().enumerate() {
                let source = &self.state.heap.sources[around.base + at];
                let is_kept = gone.is_keys && how == Change::Entry;

                if !is_kept && !source.is_disjoint(changed) {
                    return Some(match gone.place.ty {
                        Type::Dict(..) => wrong.or("go through a list of the keys", "in list(d):"),
                        _ => wrong.or("go through a list of its own", "in xs[:]:"),
                    });
                }
                if !gone.is_keys && self.is_coming(around, around.base + at, root, changed) {
                    return Some(wrong.or("go through a copy of everything", "in clone(xs):"));
                }
            }
        }
        None
    }

    /// Whether one of these objects is in an item of a loop that is still to come, and the loop
    /// looks at its items.
    fn is_coming(&self, around: &Loop, source: usize, root: VarId, changed: &Nodes) -> bool {
        let heap = &self.state.heap;
        let item = around.from.iter().find(|(_, at)| *at == source).map(|(item, _)| *item);

        let is_other = around.items.contains(&root) && item != Some(root);
        let is_used = item.is_some_and(|item| self.is_used_in(around, item));
        if !is_used && !is_other {
            return false;
        }

        let mut coming = heap.step(&heap.sources[source], &Step::Item);
        if let Some(item) = item {
            coming.retain(|node| !heap.vars[item].contains(node));
        }
        !heap.reach(&coming).is_disjoint(changed)
    }

    /// Notes that a variable changes, and what it is an item of.
    fn changes(&mut self, var: VarId) {
        for one in self.above(var) {
            self.vars[one].changes = true;
        }
    }
}
