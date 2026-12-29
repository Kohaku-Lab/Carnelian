//! The names for the items of what is gone through.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::check::sharing::{Nodes, Site, Step};
use crate::check::values::collections::sources::Part;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Role, Slot, VarId};
use crate::source::Span;
use crate::syntax::tree::{self, Pattern};
use crate::types::Type;

/// The variables for the items of a loop.
#[derive(Default)]
pub struct Items {
    /// All of them, from the left to the right.
    pub vars: Vec<VarId>,
    /// The same ones for each thing that is gone through.
    pub slots: Vec<Slot>,
}

impl Checker {
    /// Variables for the names behind `for`, each with an item of `part`.
    pub fn items(&mut self, target: &Pattern, part: &Part, read_only: bool) -> Items {
        let mut found = Items::default();
        self.bind(target, part, &mut found, read_only);

        // A name stands for one thing.
        let mut names = HashSet::new();
        for item in &found.vars {
            let variable = &self.vars[*item];
            if variable.name != "_" && !names.insert(variable.name.clone()) {
                let message = format!("there are two names `{}`", variable.name);
                let span = target.span();
                self.wrong(Kind::Name, span, message);
            }
        }

        if let Some(around) = self.loops.last_mut() {
            around.items = found.vars.clone();
        }
        found
    }

    /// Lets the names of a pattern mean the parts of an item.
    fn bind(&mut self, target: &Pattern, part: &Part, found: &mut Items, read_only: bool) {
        match (target, part) {
            (Pattern::Name(name), Part::One { ty, from, .. }) => {
                let (at, items) = self.next_item(ty, from.as_deref(), name.span, read_only);
                let var = self.item_var(name, ty.clone(), from.as_deref().cloned(), items);
                self.comes_from(var, at);
                found.vars.push(var);
                found.slots.push(Slot::One(var));
            }

            (Pattern::Several(names), Part::Several(parts)) if names.len() == parts.len() => {
                names
                    .iter()
                    .zip(parts)
                    .for_each(|(name, part)| self.bind(name, part, found, read_only));
            }

            // A tuple or list has no name here, and each of its parts has one.
            (Pattern::Several(names), Part::One { ty, from, .. })
                if matches!(ty, Type::List(_))
                    || matches!(ty, Type::Tuple(parts) if parts.len() == names.len()) =>
            {
                let (at, items) = self.next_item(ty, from.as_deref(), target.span(), read_only);
                let whole = self.variable("", ty.clone(), Role::Item, target.span());
                self.vars[whole].from = from.as_deref().cloned();
                self.state.heap.vars[whole] = items;
                self.comes_from(whole, at);

                let whole = self.local(whole, target.span());
                let slot = self.bind_parts(target, whole, found);
                found.slots.push(slot);
            }

            (_, part) => self.no_names(target, part, found),
        }
    }

    /// Lets the names of a pattern mean the parts of a tuple, which is at `place`.
    fn bind_parts(&mut self, target: &Pattern, place: Expr, found: &mut Items) -> Slot {
        let names = match target {
            Pattern::Name(name) => {
                let nodes = self.nodes(&place);
                let var = self.item_var(name, place.ty.clone(), Some(place), nodes);
                found.vars.push(var);
                return Slot::One(var);
            }
            Pattern::Several(names) => names,
        };

        let types = self.parts_for(names.len(), &place.ty, target.span());
        let list = matches!(place.ty, Type::List(_));
        let slots = names.iter().zip(types).enumerate().map(|(at, (name, ty))| {
            let (of, span) = (Box::new(place.clone()), place.span);
            let kind = if list {
                let at = Box::new(Expr { kind: ExprKind::Int(at as i64), ty: Type::Int, span });
                ExprKind::Index { of, at }
            } else {
                ExprKind::Part { of, at }
            };
            self.bind_parts(name, Expr { kind, ty, span }, found)
        });

        if list {
            Slot::List(slots.collect(), target.span())
        } else {
            Slot::Several(slots.collect())
        }
    }

    /// Says that a pattern has other names than an item has parts.
    fn no_names(&mut self, target: &Pattern, part: &Part, found: &mut Items) {
        let count = match part {
            Part::One { ty: Type::Broken, .. } => 0,
            Part::One { ty: Type::Tuple(parts), .. } => parts.len(),
            Part::One { .. } => 1,
            Part::Several(parts) => parts.len(),
        };

        if count > 0 {
            let what = if count == 1 { "value" } else { "values" };
            let message = format!("each item is {count} {what} here");
            let write = format!("for {} in", ["a", "b", "c"][..count.min(3)].join(", "));
            self.wrong_type(target.span(), message, "a name for each", write);
        }
        target.names().into_iter().for_each(|name| {
            let var = self.item_var(name, Type::Broken, None, Nodes::new());
            found.vars.push(var);
        });
    }

    /// Where the next thing is that the innermost loop goes through and has no name for, and the next
    /// item of it, for what stands at `span`.
    fn next_item(
        &mut self,
        ty: &Type,
        from: Option<&Expr>,
        span: Span,
        read_only: bool,
    ) -> (Option<usize>, Nodes) {
        let mut step = Step::Item;
        let at = from.and_then(|_| {
            let around = self.loops.last()?;
            if around.places.get(around.from.len()).is_some_and(|gone| gone.is_keys) {
                step = Step::Key;
            }
            Some(around.base + around.from.len())
        });

        let heap = &mut self.state.heap;
        let nodes = match at {
            Some(at) if ty.can_change() => {
                let items = heap.step(&heap.sources[at], &step);
                if read_only {
                    items
                } else {
                    heap.focus_next(&items, Site::new(span, Site::FOCUS))
                }
            }
            _ => Nodes::new(),
        };

        (at, nodes)
    }

    /// Notes which of the things that loops go through an item is from.
    fn comes_from(&mut self, var: VarId, at: Option<usize>) {
        if let (Some(at), Some(around)) = (at, self.loops.last_mut()) {
            around.from.push((var, at));
        }
    }

    /// The variable for an item.
    pub fn item_var(
        &mut self,
        name: &tree::Name,
        ty: Type,
        from: Option<Expr>,
        nodes: Nodes,
    ) -> VarId {
        let var = self.variable(&name.text, ty, Role::Item, name.span);
        if let Some(from) = &from {
            self.holds_on(var, from);
        }
        self.vars[var].from = from;
        self.state.heap.vars[var] = nodes;
        self.name_var(name, var);
        var
    }

    /// What an item is one of, by the names of the program.
    pub fn origin(&self, var: VarId) -> Option<Expr> {
        let from = self.vars[var].from.clone()?;
        match from.root() {
            Some(root) if self.vars[root].name.is_empty() => self.origin(root),
            _ => Some(from),
        }
    }
}
