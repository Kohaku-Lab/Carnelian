//! The names for the items of what is gone through.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::check::sharing::{Nodes, Site, Step};
use crate::check::values::collections::sources::Part;
use crate::diagnostics::Kind;
use crate::program::{Expr, Role, VarId};
use crate::source::Span;
use crate::syntax::tree::{self, Pattern};
use crate::types::Type;

impl Checker {
    /// Variables for the names behind `for`, each with an item of `part`.
    pub fn items(&mut self, target: &Pattern, part: &Part) -> Vec<VarId> {
        let mut found = Vec::new();
        self.bind(target, part, &mut found);

        // A name stands for one thing.
        let mut names = HashSet::new();
        for item in &found {
            let variable = &self.vars[*item];
            if variable.name != "_" && !names.insert(variable.name.clone()) {
                let message = format!("there are two names `{}`", variable.name);
                let span = target.span();
                self.wrong(Kind::Name, span, message);
            }
        }

        if let Some(around) = self.loops.last_mut() {
            around.items = found.clone();
        }
        found
    }

    /// Lets the names of a pattern mean the parts of an item.
    fn bind(&mut self, target: &Pattern, part: &Part, found: &mut Vec<VarId>) {
        match (target, part) {
            (Pattern::Name(name), Part::One { ty, from, .. }) => {
                let at = from.as_ref().and_then(|_| self.next_source());
                let items = match at {
                    Some(at) if ty.can_change() => self.next_item(at, name.span),
                    _ => Nodes::new(),
                };

                let var = self.item_var(name, ty.clone(), from.clone(), items);
                if let (Some(at), Some(around)) = (at, self.loops.last_mut()) {
                    around.from.push((var, at));
                }
                found.push(var);
            }
            (Pattern::Several(names), Part::Several(parts)) if names.len() == parts.len() => {
                names.iter().zip(parts).for_each(|(name, part)| self.bind(name, part, found));
            }

            (_, part) => {
                let count = match part {
                    Part::One { ty: Type::Broken, .. } => 0,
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
                    found.push(self.item_var(name, Type::Broken, None, Nodes::new()));
                });
            }
        }
    }

    /// Where the next thing is that the innermost loop goes through and has no name for.
    fn next_source(&self) -> Option<usize> {
        self.loops.last().map(|around| around.base + around.from.len())
    }

    /// Takes the next item of what loops go through at `at`, for the name at `span`.
    fn next_item(&mut self, at: usize, span: Span) -> Nodes {
        let heap = &mut self.state.heap;
        let items = heap.step(&heap.sources[at], &Step::Item);
        heap.focus_next(&items, Site::new(span, Site::FOCUS))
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
}
