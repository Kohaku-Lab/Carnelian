//! Which names change, and which lists can hold references instead of copies.

use std::collections::{HashMap, HashSet};

use crate::program::{Comprehension, Expr, ExprKind, Function, StmtKind};

/// What is known about the names of a function before it is lowered.
#[derive(Default)]
pub struct Plan {
    /// How often each name gets a value.
    assigned: HashMap<String, usize>,
    sorted: HashSet<String>,
    params: HashSet<String>,
    /// The lists that hold references.
    views: HashSet<String>,
    /// Every name in the function.
    names: HashSet<String>,
}

impl Plan {
    /// The plan for a function.
    pub fn new(function: &Function) -> Self {
        let mut plan = Plan::default();
        plan.params.extend(function.params.iter().map(|param| param.name.clone()));
        plan.names.extend(plan.params.iter().cloned());

        // What happens to the names.
        let mut copied = HashSet::new();
        for line in &function.body {
            if let StmtKind::Assign { name, .. } = &line.kind {
                *plan.assigned.entry(name.clone()).or_default() += 1;
                plan.names.insert(name.clone());
            }
            if let Some(value) = line.value() {
                plan.see(value);
                copies(value, false, &mut copied);
            }
        }

        // The lists that can hold references, from the first line on.
        for line in &function.body {
            if let StmtKind::Assign { name, value } = &line.kind {
                if !copied.contains(name) && plan.is_view(name, value) {
                    plan.views.insert(name.clone());
                }
            }
        }

        plan
    }

    /// Notes the names in a value, and what is sorted there.
    fn see(&mut self, value: &Expr) {
        self.names.extend(value.names().into_iter().map(str::to_owned));

        value.walk(&mut |one| {
            if let ExprKind::Sort(sort) = &one.kind {
                self.sorted.insert(sort.list.clone());
            }
        });
    }

    /// Whether the list `name`, made by `value`, can hold references to what it is made from.
    fn is_view(&self, name: &str, value: &Expr) -> bool {
        let ExprKind::Comprehension(made) = &value.kind else {
            return false;
        };
        let Comprehension { element, name: item, source, .. } = &**made;

        let is_new = self.assigned[name] == 1 && !self.params.contains(name);
        let is_part = !element.ty.is_plain() && element.root() == Some(item);
        let stays = source.root().is_some_and(|root| self.views.contains(root) || self.stays(root));

        is_new && is_part && stays
    }

    /// Whether a name keeps the value it has first.
    fn stays(&self, name: &str) -> bool {
        let first = usize::from(!self.params.contains(name));
        let assigned = self.assigned.get(name).copied().unwrap_or(0);

        assigned <= first && !self.sorted.contains(name)
    }

    /// Whether the list `name` holds references.
    pub fn holds_references(&self, name: &str) -> bool {
        self.views.contains(name)
    }

    /// Whether a name changes after its first value.
    pub fn changes(&self, name: &str) -> bool {
        self.assigned.get(name).is_some_and(|count| *count > 1) || self.sorted.contains(name)
    }

    /// Whether `name` is a parameter.
    pub fn is_param(&self, name: &str) -> bool {
        self.params.contains(name)
    }

    /// A name that begins with `wanted` and means nothing yet.
    pub fn free(&self, wanted: &str) -> String {
        let mut name = wanted.to_owned();
        while self.names.contains(&name) {
            name.push('_');
        }
        name
    }
}

/// Collects the names whose value is needed as a whole. `is_read` says that what is around `value`
/// only looks at its items.
fn copies(value: &Expr, is_read: bool, found: &mut HashSet<String>) {
    match &value.kind {
        ExprKind::Local(name) => {
            if !is_read {
                found.insert(name.clone());
            }
        }

        ExprKind::Len(of) => copies(of, true, found),
        ExprKind::Index { of, at } => {
            copies(of, true, found);
            copies(at, false, found);
        }
        ExprKind::Slice { of, from, to } => {
            copies(of, is_read, found);
            from.iter().chain(to).for_each(|end| copies(end, false, found));
        }

        ExprKind::Comprehension(one) => {
            copies(&one.source, true, found);
            copies(&one.element, false, found);
            one.conditions.iter().for_each(|condition| copies(condition, false, found));
        }
        _ => value.children().into_iter().for_each(|child| copies(child, false, found)),
    }
}
