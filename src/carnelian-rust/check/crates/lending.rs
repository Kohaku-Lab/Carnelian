//! Values that look into others: which ones, and that these stay as they are meanwhile.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::Signature;
use crate::program::{Expr, ExprKind, Mode, Role, VarId};
use crate::source::Span;
use crate::syntax::tree;

impl Checker {
    /// The owners and any temporary that the result of a Rust call borrows.
    pub fn looked_into(
        &self,
        signature: &Signature,
        of: Option<&Expr>,
        args: &[Expr],
    ) -> (Vec<VarId>, Option<Span>) {
        let mut found = HashSet::new();
        let mut temporary = None;
        for at in &signature.lends {
            temporary = self.lend_out(&args[*at], &mut found).or(temporary);
        }

        if let Some(of) = of {
            if signature.lends_itself {
                temporary = self.lend_out(of, &mut found).or(temporary);
            } else {
                found.extend(self.owners(of));
            }
        }

        let mut found: Vec<_> = found.into_iter().collect();
        found.sort_unstable();
        (found, temporary)
    }

    /// Follows a borrowed reference to its owner, stopping at an owned temporary.
    fn lend_out(&self, value: &Expr, found: &mut HashSet<VarId>) -> Option<Span> {
        found.extend(self.owners(value));
        match &value.kind {
            ExprKind::Text(_) | ExprKind::Broken => return None,
            ExprKind::Rust(call) if call.lends_reference() => return call.temporary,
            _ => {}
        }

        if let Some(root) = value.root().filter(|root| self.can_lend(value, *root)) {
            found.insert(root);
            return None;
        }
        Some(value.span)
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
        let is_watched = !value.ty.can_change() || value.ty.foreign().is_some();
        is_watched && role != Role::Waiting && (is_name || is_read && value.is_direct())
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
        if self.by_steps {
            return;
        }
        if !self.vars[var].ty.foreign().is_some_and(|one| one.borrows) {
            return;
        }

        if self.vars[var].role != Role::Item {
            self.check_temporary(value);
        }
        let owners = self.owners(value);
        self.pin(&owners);
        self.vars[var].looks_into = owners.into_iter().collect();
    }

    /// Checks the lifetime of the result that survives the statement.
    fn check_temporary(&mut self, value: &Expr) {
        match &value.kind {
            ExprKind::Rust(call) => {
                let Some(span) = call.temporary else { return };
                let message = "the result looks into this, which has no name that stays";
                let wrong = Diagnostic::new(Kind::Type, span, message);
                self.found.push(wrong.or("give it one on a line before", "looked = ..."));
            }

            ExprKind::Handled { call, .. } => self.check_temporary(call),
            ExprKind::Hold { body, .. } => self.check_temporary(body),
            ExprKind::Known(inner) | ExprKind::Some(inner) => self.check_temporary(inner),
            ExprKind::Choice { yes, no, .. } => {
                self.check_temporary(yes);
                self.check_temporary(no);
            }
            _ => {}
        }
    }

    /// An entry remains in its dictionary until the last use of its name.
    pub fn borrow_entry(&mut self, var: VarId, value: &Expr) {
        if self.by_steps {
            return;
        }
        let Some(root) = value.root() else { return };
        self.pin(&HashSet::from([root]));
        let entry = &mut self.vars[var];
        entry.from = Some(value.clone());
        entry.has_alias = true;
        entry.looks_into.push(root);
    }

    /// An exclusive entry borrow rules out reading the whole dictionary too.
    pub fn borrowed_entry(&self, owner: VarId, end: usize) -> Option<String> {
        if !self.vars[owner].is_lent {
            return None;
        }
        let looks = |v: VarId| {
            self.vars[v].from.as_ref().is_some_and(Expr::inserts_entry)
                && self.vars[v].looks_into.contains(&owner)
        };
        self.name_used(looks, end)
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
        if self.by_steps {
            return;
        }
        if let Some(message) = self.still_lent(var, &name.text, end) {
            self.wrong_type(name.span, message, "use another name", "other = ...".to_owned());
        }
    }

    /// Checks that nothing looks into a value that changes at `span`.
    pub fn can_change_now(&mut self, var: VarId, written: &str, span: Span) {
        if self.by_steps {
            return;
        }
        if self.held.contains(&var) {
            // The name was refused already.
            return;
        }
        if let Some(message) = self.still_lent(var, written, span.end) {
            let wrong = Diagnostic::new(Kind::Type, span, message);
            self.found.push(wrong.or("keep what you need of that before", "kept = ..."));
        }
    }

    /// Who looks into a variable behind the place `end`, in words.
    fn still_lent(&self, var: VarId, name: &str, end: usize) -> Option<String> {
        if !self.vars[var].is_lent {
            return None;
        }

        // What the loops around this line go through, and what has a name.
        let mut places = self.loops.iter().flat_map(|one| &one.places);
        let is_walked = places.any(|gone| self.owners(&gone.place).contains(&var));
        let looks = |one: VarId| self.vars[one].looks_into.contains(&var);

        match self.name_used(looks, end) {
            Some(user) => Some(format!("`{user}` still looks into `{name}`")),
            None => is_walked.then(|| format!("the loop still looks into `{name}`")),
        }
    }

    /// The first name for one of these variables that the program says behind the place `end`.
    fn name_used(&self, is_it: impl Fn(VarId) -> bool, end: usize) -> Option<String> {
        let names = self.around.iter().chain([&self.names]).flat_map(|names| names.values());
        let users = names.filter(|binding| binding.place.root().is_some_and(&is_it));
        users.filter(|binding| self.is_used(binding, end)).map(|one| one.name.clone()).min()
    }

    /// Checks a value that is given away by what ends at `end`. One that nobody can copy is gone then.
    pub fn hands_on(&mut self, value: &Expr, end: usize) {
        let Some(name) = self.never_copied(&value.ty) else {
            return;
        };
        let Some(root) = value.root().filter(|_| value.is_place()) else {
            return;
        };

        let again = self.name_used(|var| var == root, end);
        let looker = self.still_lent(root, &self.vars[root].name, end);
        self.handed_on.insert(value.span.start);

        let message = match (again, looker) {
            (Some(again), _) if again.starts_with("with.") => {
                format!("this uses up the `{name}`, and the `with` around it still has to end it")
            }
            (Some(again), _) => format!("this uses up the `{name}`, and `{again}` is used later"),
            (_, Some(looker)) => format!("this uses up the `{name}`, and {looker}"),
            _ if self.is_own_name(value, root) => return,
            _ => return self.not_its_own(&name, value.span),
        };
        let wrong = Diagnostic::new(Kind::Type, value.span, message);
        self.found.push(wrong.or("make another one for that", "other = ..."));
    }

    /// Checks a value that a `with` closes, whose lines are over. Nobody else can have it.
    pub fn is_closed(&mut self, value: &Expr, root: VarId, end: usize) {
        let name = self.never_copied(&value.ty).unwrap_or_default();
        if !self.is_own_name(value, root) {
            return self.not_its_own(&name, value.span);
        }

        // A name from outside of this block, or of a loop around it, comes back.
        let names = self.names.values().filter(|one| !one.name.starts_with("with."));
        let outer = names.filter(|one| one.place.root() == Some(root));
        let outer = outer.filter(|one| {
            one.depth < self.depth || self.loops.iter().any(|around| one.site < around.span.start)
        });
        let again = outer.filter(|one| self.is_used(one, end)).map(|one| one.name.clone()).min();

        let who = match (again, self.still_lent(root, "it", end)) {
            (Some(again), _) => format!("`{again}` is used later"),
            (_, Some(looker)) => looker,
            _ => return,
        };
        let message = format!("the `with` closes the `{name}`, and {who}");
        let wrong = Diagnostic::new(Kind::Type, value.span, message);
        self.found.push(wrong.or("make another one for that", "other = ..."));
    }

    /// Checks a value that a function gives back. One that nobody can copy has to be its own.
    pub fn hands_back(&mut self, value: &Expr) {
        let Some(name) = self.never_copied(&value.ty) else {
            return;
        };
        let Some(root) = value.root().filter(|_| value.is_place()) else {
            return;
        };
        self.handed_on.insert(value.span.start);
        if !self.is_own_name(value, root) {
            return self.not_its_own(&name, value.span);
        }

        // Rust ends what looks into it only behind the `return`.
        let names = self.around.iter().chain([&self.names]).flat_map(|names| names.values());
        let looks = |one: VarId| self.vars[one].looks_into.contains(&root);
        let mut lookers = names.filter(|one| one.place.root().is_some_and(looks));
        if let Some(looker) = lookers.next().map(|one| one.name.clone()) {
            let message = format!("this leaves the function, and `{looker}` still looks into it");
            let wrong = Diagnostic::new(Kind::Type, value.span, message);
            self.found.push(wrong.or("do that in a function of its own", "def f(...):"));
        }
    }

    /// Whether a value is a whole variable that belongs to the function at hand.
    fn is_own_name(&self, value: &Expr, root: VarId) -> bool {
        let is_name = match &value.kind {
            ExprKind::Local(_) => true,
            ExprKind::Known(inner) => matches!(inner.kind, ExprKind::Local(_)),
            _ => false,
        };
        is_name && matches!(self.vars[root].role, Role::Local | Role::Param(Mode::Take))
    }

    /// Says that somebody else has a value that would be gone.
    fn not_its_own(&mut self, name: &str, span: Span) {
        let message = format!("this uses up the `{name}`, which belongs to somebody else");
        let wrong = Diagnostic::new(Kind::Type, span, message);
        self.found.push(wrong.or("ask the caller for the thing itself", format!("it: own {name}")));
    }

    /// Says that a value that looks into something is given to a name from outside of its block.
    pub fn ends_here(&mut self, ty: &str, span: Span) {
        let message = format!("a `{ty}` looks into something else, and does not leave its block");
        self.wrong_type(span, message, "keep what you need of it", "kept = ...".to_owned());
    }
}
