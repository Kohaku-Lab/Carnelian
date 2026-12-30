//! Names that get a value.

use crate::check::checker::Checker;
use crate::check::declarations::is_entered;
use crate::check::flow::Binding;
use crate::check::values::fitted;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Mode, Role, StmtKind, VarId};
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// `name: ty = value`.
    pub fn assign(
        &mut self,
        name: &tree::Name,
        ty: Option<&tree::TypeName>,
        value: &tree::Expr,
    ) -> StmtKind {
        self.is_not_const(name);
        let said = ty.map(|written| self.type_of(written));
        if self.discarded_name(&name.text) {
            let value = self.assigned("_", said.as_ref(), value);
            if self.by_steps {
                return StmtKind::Value(value);
            }
            let var = self.variable("_", value.ty.clone(), Role::Local, name.span);
            return StmtKind::Set { var, value, is_first: true };
        }

        // The name of a `with` is a new one each time.
        let is_new = self.by_steps && is_entered(value);
        let before = self.names.get(&name.text).filter(|_| !is_new).cloned();
        let known = self.type_of_name(&name.text).filter(|_| !is_new);

        if let (Some(known), Some(said)) = (&known, &said) {
            if !known.takes(said) {
                let message = format!("`{}` is {known} already", name.text);
                self.wrong(Kind::Type, name.span, message);
            }
        }

        let wanted = known.or(said).or_else(|| self.empty_local(name, value));
        if let Some(line) = self.assigned_lambda(name, before.clone(), wanted.as_ref(), value) {
            return line;
        }

        let previous = before.as_ref().map(|one| &one.place);
        let found = self.found.len();
        let hint = wanted.as_ref().filter(|_| !previous.is_some_and(|of| self.awaits_type(of)));
        let value = self.assigned(&name.text, hint, value);
        if let Some(of) = previous {
            self.infer_collection(of, &value.ty, name.span);
            self.collection_origin(of, found, value.span.start);
        }
        let ty = wanted.unwrap_or_else(|| self.initial_type(name, &value));

        self.let_name(name, before, ty, value)
    }

    /// Gives a name a value that is there already.
    pub fn assign_made(&mut self, name: &tree::Name, value: Expr) -> StmtKind {
        let before = self.names.get(&name.text).cloned();
        let given = value.ty.clone();
        let ty = self.type_of_name(&name.text).unwrap_or(given.clone());

        let value = fitted(value, &ty);
        if !ty.takes(&value.ty) {
            let message = format!("`{}` is {ty}, and this is {given}", name.text);
            self.wrong(Kind::Type, name.span, message);
        }
        self.let_name(name, before, ty, value)
    }

    /// Keeps the type known at the assignment until another write or a branch joins it.
    pub(crate) fn let_name(
        &mut self,
        name: &tree::Name,
        before: Option<Binding>,
        ty: Type,
        value: Expr,
    ) -> StmtKind {
        let has_value = matches!(value.kind, ExprKind::Some(_));
        let inner = match &value.kind {
            ExprKind::Some(one) => one.as_ref(),
            _ => &value,
        };
        let tag = match &inner.kind {
            ExprKind::Variant { name, .. } if inner.ty.union().is_some() => Some(name.clone()),
            _ => None,
        };

        let line = self.bind_value(name, before, ty, value);
        self.gets(&name.text, has_value);
        if let Some(tag) = tag {
            if let Some(place) = self.place_of(&name.text, true) {
                self.selected(&place, &tag);
            }
        }
        line
    }

    /// Lets a name have a value, which meant something `before`.
    fn bind_value(
        &mut self,
        name: &tree::Name,
        before: Option<Binding>,
        ty: Type,
        value: Expr,
    ) -> StmtKind {
        // A name from an outer block keeps its variable, which is needed after this block.
        let is_held = self.is_only_held(&name.text, name.span.start, None);
        let before = before.filter(|before| !self.is_done_with(before));
        let outer = before.as_ref().filter(|before| before.depth < self.depth && !is_held);
        if let Some(outer) = outer {
            return self.set_outer(name, outer, ty, value);
        }

        let is_apart = self.apart.contains(&name.span.start);
        let is_there = value.is_steady() || value.is_fixed() && value.ty.can_change();
        let is_part = !value.is_steady()
            && self.is_lasting(&value)
            && !self.in_place.contains(&name.span.start);
        if is_part {
            self.parts.insert(name.span.start);
        }
        if is_there && !value.ty.is_plain() && !is_apart && !is_part && !self.by_steps {
            self.alias(name, value.clone());

            // An item may not be there, and the program stops here then.
            return match value.is_steady() {
                true => StmtKind::Pass,
                false => StmtKind::Value(value),
            };
        }
        self.set_here(name, before, ty, value)
    }

    /// Whether a place belongs to something that the function only reads, so that a reference to it stays good.
    fn is_lasting(&self, place: &Expr) -> bool {
        let Some(root) = place.root() else {
            return false;
        };
        match (&self.vars[root].role, &self.vars[root].from) {
            (Role::Me(Mode::Read) | Role::Param(Mode::Read), _) => true,
            (Role::Item, Some(from)) => self.is_lasting(from),
            _ => false,
        }
    }

    /// Lets the names of parts that change mean the place itself. The function is checked again then.
    pub fn mean_places(&mut self) {
        if self.by_steps {
            return;
        }
        let changed = self.vars.iter().filter(|var| var.role == Role::Local && var.changes);
        let sites: Vec<usize> = changed.map(|var| var.site).collect();

        for site in sites {
            let is_part = self.parts.contains(&site) && !self.apart.contains(&site);
            self.again |= is_part && self.in_place.insert(site);
        }
    }

    /// The type a name has, unless it has no value yet.
    pub(super) fn type_of_name(&self, name: &str) -> Option<Type> {
        let place = self.place_of(name, true)?;
        (place.ty != Type::Broken).then_some(place.ty)
    }

    /// What a name means. Without `even_unset` it needs a value by now.
    pub fn place_of(&self, name: &str, even_unset: bool) -> Option<Expr> {
        let binding = if even_unset { self.names.get(name) } else { self.meaning(name) }?;
        let mut place = binding.place.clone();
        if let ExprKind::Local(var) = place.kind {
            place.ty = self.vars[var].ty.clone();
        }
        Some(place)
    }

    /// Gives a value to a name that means something since `before`, in a block around this one.
    fn set_outer(
        &mut self,
        name: &tree::Name,
        before: &Binding,
        ty: Type,
        value: Expr,
    ) -> StmtKind {
        let ExprKind::Local(var) = before.place.kind else {
            self.set_apart(before.site);
            return StmtKind::Pass;
        };

        if self.vars[var].site != before.site {
            self.set_apart(before.site);
            return StmtKind::Pass;
        }

        if matches!(self.vars[var].role, Role::Param(Mode::Mutable) | Role::Me(_)) {
            let message = format!("`{}` is what the caller gave, on every way", name.text);
            self.wrong_type(name.span, message, "use another name", "own = ...".to_owned());
            return StmtKind::Pass;
        }

        let role = self.vars[var].role;
        if matches!(role, Role::Param(_)) || !self.by_steps && role != Role::Local {
            self.again |= self.apart.insert(before.site);
            return StmtKind::Pass;
        }

        if matches!(value.kind, ExprKind::Local(one) if one == var) {
            return StmtKind::Pass;
        }
        if let Some(one) = ty.foreign().filter(|one| one.borrows) {
            self.ends_here(one.name(), name.span);
            return StmtKind::Pass;
        }

        // Other names for this variable would change with it.
        self.lose(|alias| alias.place.root() == Some(var));

        if self.state.unset.remove(&var) {
            self.vars[var].ty = ty;
        } else {
            self.vars[var].changes = true;
        }
        self.fill(name, var, value, false)
    }

    /// Gives a value to a name that is new, or has its meaning since `before` in this block.
    fn set_here(
        &mut self,
        name: &tree::Name,
        before: Option<Binding>,
        ty: Type,
        value: Expr,
    ) -> StmtKind {
        let entry = value.inserts_entry() && ty.can_change() && !self.by_steps;
        if let Some(Expr { kind: ExprKind::Local(var), .. }) = before.map(|before| before.place) {
            let variable = &self.vars[var];
            let looks = ty.foreign().is_some_and(|one| one.borrows) || entry;

            if self.by_steps && variable.is_lent && matches!(variable.role, Role::Param(_)) {
                self.again |= self.apart.insert(variable.site);
                return StmtKind::Pass;
            }

            if variable.role == Role::Local && !variable.has_alias && !looks {
                match self.state.unset.remove(&var) {
                    true => self.vars[var].ty = ty,
                    false => self.vars[var].changes = true,
                }
                return self.fill(name, var, value, false);
            }
        }

        let var = self.variable(&name.text, ty, Role::Local, name.span);
        if entry {
            self.borrow_entry(var, &value);
        } else if self.cursors.contains(&name.span.start) {
            self.vars[var].from = Some(value.clone());
        }

        let line = self.fill(name, var, value, true);
        if self.relinks.iter().any(|r| r.take_site == Some(name.span.start)) {
            if let StmtKind::Set { value, .. } = &line {
                self.take_relink_field(var, value, name.span);
            }
        }
        self.name_var(name, var);
        line
    }

    /// Puts a value into the variable of a name.
    fn fill(&mut self, name: &tree::Name, var: VarId, value: Expr, is_first: bool) -> StmtKind {
        if !is_first {
            self.no_longer_lent(var, name, value.span.end);
        }
        self.holds_on(var, &value);
        self.looks_on(var, &value);
        if !is_first {
            self.nobody_looks(var, name.span);
        }

        self.land(var, &value);
        self.replaced(&self.local(var, name.span), true);
        self.moved(var);
        if !is_first {
            self.invalidate_var(var);
        }

        StmtKind::Set { var, value, is_first }
    }

    /// The value a name gets. `wanted` is the type of the name, if it has one already.
    fn assigned(&mut self, name: &str, wanted: Option<&Type>, value: &tree::Expr) -> Expr {
        let Some(wanted) = wanted else {
            return self.assigned_untyped(name, value);
        };
        self.expected(value, wanted, |given| format!("`{name}` is {wanted}, and this is {given}"))
    }
}
