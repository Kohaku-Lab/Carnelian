//! Which variables change, which lists can hold references instead of copies, and what each variable
//! is called in Rust.

use std::collections::HashSet;

use crate::lower::names::name;
use crate::program::{self, Expr, ExprKind, Role, StmtKind, VarId, Variable};
use crate::types::builtins::Function;

/// What is known about the variables of a function before it is lowered.
#[derive(Default)]
pub struct Plan {
    /// How often each variable gets a value.
    assigned: Vec<usize>,
    /// Those that are changed where they are.
    changed: HashSet<VarId>,
    /// The lists that hold references.
    views: HashSet<VarId>,
    /// The name of each variable in Rust.
    names: Vec<String>,
    /// Every name that means something in the function.
    taken: HashSet<String>,
}

impl Plan {
    /// The plan for a function.
    pub fn new(function: &program::Function) -> Self {
        let mut plan = Plan { assigned: vec![0; function.vars.len()], ..Plan::default() };

        // What happens to the variables.
        let mut copied = HashSet::new();
        for line in &function.body {
            if let StmtKind::Set { var, .. } = &line.kind {
                plan.assigned[*var] += 1;
            }
            if let Some(value) = line.value() {
                plan.see(value);
                copies(value, false, &mut copied);
            }
        }
        plan.name(&function.vars);

        // The lists that can hold references, from the first line on.
        for line in &function.body {
            if let StmtKind::Set { var, value, .. } = &line.kind {
                if !copied.contains(var) && plan.can_be_view(*var, value) {
                    plan.views.insert(*var);
                }
            }
        }

        plan
    }

    /// Notes the functions in a value, and what is changed there.
    fn see(&mut self, value: &Expr) {
        self.taken.extend(value.functions().into_iter().map(name));

        value.walk(&mut |one| {
            if let ExprKind::Sort(sort) = &one.kind {
                self.changed.extend(sort.list.root());
            }
        });
    }

    /// Finds a name for each variable. Two may have the same as long as no other name means one of
    /// them: the later one hides the earlier, as it does in the program.
    fn name(&mut self, vars: &[Variable]) {
        // A value that waits is needed only inside of its own block, but hides what is around it.
        let is_named = |var: &&Variable| var.role != Role::Waiting;
        let mut hidden = self.taken.clone();
        hidden.extend(vars.iter().filter(is_named).map(|var| name(&var.name)));
        self.taken.extend(vars.iter().map(|var| name(&var.name)));

        for (at, var) in vars.iter().enumerate() {
            let mut same = vars[..at].iter().filter(|other| other.name == var.name);
            let rust = match var.role {
                Role::Waiting => free(&name(&var.name), &hidden),
                _ if same.any(|other| other.has_alias) => self.free(&name(&var.name)),
                _ => name(&var.name),
            };

            self.taken.insert(rust.clone());
            self.names.push(rust);
        }
    }

    /// Whether the list `var`, made by `value`, can hold references to what it is made from.
    fn can_be_view(&self, var: VarId, value: &Expr) -> bool {
        let ExprKind::Comprehension(made) = &value.kind else {
            return false;
        };

        let is_part = !made.element.ty.is_plain() && made.element.root() == Some(made.item);
        let stays = made.source.root().is_some_and(|root| {
            self.views.contains(&root) || self.assigned[root] <= 1 && !self.changed.contains(&root)
        });

        self.assigned[var] == 1 && is_part && stays
    }

    /// Whether the list `var` holds references.
    pub fn is_view(&self, var: VarId) -> bool {
        self.views.contains(&var)
    }

    /// Whether a variable changes after its first value.
    pub fn changes(&self, var: VarId) -> bool {
        self.assigned[var] > 1 || self.changed.contains(&var)
    }

    /// The name of a variable in Rust.
    pub fn rust(&self, var: VarId) -> String {
        self.names[var].clone()
    }

    /// Gives a variable another name in Rust, and gives back the one it had.
    pub fn rename(&mut self, var: VarId, rust: String) -> String {
        std::mem::replace(&mut self.names[var], rust)
    }

    /// A name that begins with `wanted` and means nothing yet.
    pub fn free(&self, wanted: &str) -> String {
        free(wanted, &self.taken)
    }

    /// Whether a value says the name `rust`, of a variable or a function.
    pub fn says(&self, value: &Expr, rust: &str) -> bool {
        value.vars().into_iter().any(|var| self.names[var] == rust)
            || value.functions().into_iter().any(|function| name(function) == rust)
    }
}

/// A name that begins with `wanted` and is not among those that are taken.
fn free(wanted: &str, taken: &HashSet<String>) -> String {
    let mut name = wanted.to_owned();
    while taken.contains(&name) {
        name.push('_');
    }
    name
}

/// Collects the variables whose value is needed as a whole. `is_read` says that what is around
/// `value` only looks at its items.
fn copies(value: &Expr, is_read: bool, found: &mut HashSet<VarId>) {
    match &value.kind {
        ExprKind::Local(var) => {
            if !is_read {
                found.insert(*var);
            }
        }

        ExprKind::Truth(of) => copies(of, true, found),
        ExprKind::Builtin { function: Function::Len, args } => {
            args.iter().for_each(|arg| copies(arg, true, found));
        }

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
        ExprKind::Sort(one) => {
            copies(&one.list, true, found);
            let key = one.key.iter().map(|key| &key.value);
            key.chain(&one.reverse).for_each(|inner| copies(inner, false, found));
        }
        _ => value.children().into_iter().for_each(|child| copies(child, false, found)),
    }
}
