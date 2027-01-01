//! The names for the items of what is gone through.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::check::values::collections::sources::Part;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Role, Slot, VarId};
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

/// A name for one input to a loop's assignment, distinct from every user name.
struct PrivateItem(usize);

impl tree::VisitMut for PrivateItem {
    fn new_name(&mut self, name: &mut tree::Name) {
        name.text = format!("each.{}.{}", self.0, name.text);
    }
}

impl Checker {
    /// Each item enters the same assignment as a value on a line, before any filters.
    pub fn target_items(
        &mut self,
        target: &Pattern,
        part: &Part,
        expression: bool,
    ) -> (Items, Vec<crate::program::Stmt>) {
        if target.binds_names() {
            return (self.items(target, part), Vec::new());
        }
        if expression {
            for place in target.places() {
                let why = "a comprehension cannot change a place outside it; use a for loop";
                self.wrong(Kind::Type, place.span, why);
            }
        }

        let span = target.span();
        let mut input = part.names(span, &mut 0);
        tree::visit_pattern(&mut input, &mut PrivateItem(span.start));
        let mut items = self.items(&input, part);
        for name in target.names() {
            self.names.remove(&name.text);
        }

        let bindings = self.block(&target.clone().bind_input(input.place()));
        items.vars = target
            .names()
            .into_iter()
            .filter_map(|n| self.meaning(&n.text)?.place.root())
            .collect();
        if let Some(around) = self.loops.last_mut() {
            around.items = items.vars.clone();
        }
        (items, bindings)
    }

    /// Variables for the names behind `for`, each with an item of `part`.
    pub fn items(&mut self, target: &Pattern, part: &Part) -> Items {
        let mut found = Items::default();
        self.bind(target, part, &mut found);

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
    fn bind(&mut self, target: &Pattern, part: &Part, found: &mut Items) {
        match (target, part) {
            (Pattern::Name(name), Part::One { ty, from, .. }) => {
                let var = self.item_var(name, ty.clone(), from.as_deref().cloned());
                found.vars.push(var);
                found.slots.push(Slot::One(var));
            }

            (Pattern::Several(names), Part::Several(parts)) if part.unpacks(names.len()) => {
                names.iter().zip(parts).for_each(|(name, part)| self.bind(name, part, found));
            }

            // A tuple or list has no name here, and each of its parts has one.
            (Pattern::Several(names), Part::One { ty, from, .. }) if part.unpacks(names.len()) => {
                let whole = self.variable("", ty.clone(), Role::Item, target.span());
                self.vars[whole].from = from.as_deref().cloned();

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
                let var = self.item_var(name, place.ty.clone(), Some(place));
                found.vars.push(var);
                return Slot::One(var);
            }
            Pattern::Several(names) => names,
            Pattern::Place(_) | Pattern::Rest(_) => return Slot::Several(Vec::new()),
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
            let var = self.item_var(name, Type::Broken, None);
            found.vars.push(var);
        });
    }

    /// The variable for an item.
    pub fn item_var(&mut self, name: &tree::Name, ty: Type, from: Option<Expr>) -> VarId {
        let var = self.variable(&name.text, ty, Role::Item, name.span);
        if let Some(from) = &from {
            self.holds_on(var, from);
        }
        self.vars[var].from = from;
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
