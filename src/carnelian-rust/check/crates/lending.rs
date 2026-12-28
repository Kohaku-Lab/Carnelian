//! Values that look into others: which ones, and that these stay as they are meanwhile.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::Signature;
use crate::program::{Expr, ExprKind, Mode, Role, VarId};
use crate::source::Span;
use crate::syntax::tree;

impl Checker {
    /// The variables that the result of a call looks into.
    pub fn looked_into(
        &mut self,
        signature: &Signature,
        of: Option<&Expr>,
        args: &[Expr],
    ) -> Vec<VarId> {
        let mut found = HashSet::new();
        for at in &signature.lends {
            self.lend_out(&args[*at], &mut found);
        }

        // What a method finds in a value may look into the same things as that.
        if let Some(of) = of {
            found.extend(self.owners(of));
            if signature.lends_itself {
                self.lend_out(of, &mut found);
            }
        }

        let mut found: Vec<VarId> = found.into_iter().collect();
        found.sort_unstable();
        found
    }

    /// Notes what holds a value that something looks into. It needs a name, so that it stays.
    fn lend_out(&mut self, value: &Expr, found: &mut HashSet<VarId>) {
        found.extend(self.owners(value));

        match value.root() {
            _ if matches!(value.kind, ExprKind::Text(_) | ExprKind::Broken) => {}
            Some(root) if self.can_lend(value, root) => {
                found.insert(root);
            }

            root => {
                let message = "the result looks into this, which has no name that stays";
                let write = if root.is_some() { "looked = clone(...)" } else { "looked = ..." };
                let wrong = Diagnostic::new(Kind::Type, value.span, message);
                self.found.push(wrong.or("give it one on a line before", write));
            }
        }
    }

    /// Whether a value in the variable `root` stays where it is while the function goes on.
    fn can_lend(&self, value: &Expr, root: VarId) -> bool {
        let role = self.vars[root].role;
        let is_name = match &value.kind {
            ExprKind::Local(_) => true,
            ExprKind::Known(inner) => matches!(inner.kind, ExprKind::Local(_)),
            _ => false,
        };

        // Nobody changes a part of what is only read.
        let is_read = matches!(role, Role::Me(Mode::Read) | Role::Param(Mode::Read));
        !value.ty.can_change() && role != Role::Waiting && (is_name || is_read && value.is_direct())
    }

    /// The variables that a value looks into.
    pub fn owners(&self, value: &Expr) -> HashSet<VarId> {
        let mut found = HashSet::new();
        value.walk(&mut |one| match &one.kind {
            ExprKind::Rust(call) => found.extend(&call.looks_into),
            ExprKind::Local(var) => found.extend(&self.vars[*var].looks_into),
            _ => {}
        });
        found
    }

    /// Notes that a variable holds something that looks into others, if it does.
    pub fn holds_on(&mut self, var: VarId, value: &Expr) {
        if !self.vars[var].ty.foreign().is_some_and(|one| one.borrows) {
            return;
        }

        let owners = self.owners(value);
        self.pin(&owners);
        self.vars[var].looks_into = owners.into_iter().collect();
    }

    /// Notes that something looks into these variables. A name for one of them gets another
    /// variable when it gets another value.
    pub fn pin(&mut self, owners: &HashSet<VarId>) {
        for owner in owners {
            self.vars[*owner].has_alias = true;
            self.vars[*owner].is_lent = true;
        }
    }

    /// Checks that nothing looks into a variable any more, which gets another value on the line that
    /// ends at `end`.
    pub fn no_longer_lent(&mut self, var: VarId, name: &tree::Name, end: usize) {
        if !self.vars[var].is_lent {
            return;
        }

        // What the loops around this line go through, and what has a name.
        let mut places = self.loops.iter().flat_map(|one| &one.places);
        let is_walked = places.any(|gone| self.owners(&gone.place).contains(&var));
        let looks = |one: VarId| self.vars[one].looks_into.contains(&var);
        let names = self.around.iter().chain([&self.names]).flat_map(|names| names.values());
        let users = names.filter(|binding| binding.place.root().is_some_and(looks));
        let used = users.filter(|binding| self.is_used(binding, end));
        let user = used.map(|binding| binding.name.clone()).min();

        let message = match user {
            Some(user) => format!("`{user}` still looks into `{}`", name.text),
            None if is_walked => format!("the loop still looks into `{}`", name.text),
            None => return,
        };
        self.wrong_type(name.span, message, "use another name", "other = ...".to_owned());
    }

    /// Says that a value that looks into something is given to a name from outside of its block.
    pub fn ends_here(&mut self, ty: &str, span: Span) {
        let message = format!("a `{ty}` looks into something else, and does not leave its block");
        self.wrong_type(span, message, "keep what you need of it", "kept = ...".to_owned());
    }
}
