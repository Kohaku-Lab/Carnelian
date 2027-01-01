//! Names that get a value.

use crate::check::checker::Checker;
use crate::check::declarations::is_entered;
use crate::check::failing::Accepts;
use crate::check::flow::Binding;
use crate::check::values::{stored_numbers, unsigned_word};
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
        self.replacing_function(name);
        let said = ty.map(|written| self.type_of(written));

        if self.discarded_name(&name.text) {
            let outer = if said.is_none() {
                self.discarded.replace(Self::direct_call(value))
            } else {
                self.discarded
            };
            let value = self.assigned("_", said.as_ref(), value);
            self.discarded = outer;
            return self.discard(value);
        }

        if is_entered(value) {
            let held = self.assigned(&name.text, said.as_ref(), value);
            return self.name_entered(name, held);
        }

        let before = self.names.get(&name.text).cloned();
        let known = self.type_of_name(&name.text);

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
        self.replacing_function(name);
        let before = self.names.get(&name.text).cloned();
        let given = value.ty.clone();
        let ty = self.type_of_name(&name.text).unwrap_or(given.clone());

        let value = self.fit(value, &ty);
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

        if let Some(errors) = self.callback_issues.remove(&inner.span.start) {
            self.callback_issues.insert(name.span.start, errors);
        }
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

        self.set_here(name, before, ty, value)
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
            return StmtKind::Pass;
        };

        if self.vars[var].site != before.site {
            return self.split_alias(before, name);
        }

        if matches!(self.vars[var].role, Role::Param(Mode::Mutable) | Role::Me(_)) {
            let message = format!("`{}` is what the caller gave, on every way", name.text);
            let write = match &self.vars[var].ty {
                ty @ Type::Maybe(_) => ty.renamed(&name.text),
                _ => "own = ...".to_owned(),
            };
            self.wrong_type(name.span, message, "use another name", write);
            return StmtKind::Pass;
        }

        // A `raise` behind this line would not know which of the two goes on.
        let is_error = matches!(&self.vars[var].ty, Type::Class(of, _) if of.is_error);
        if is_error && self.vars[var].role == Role::Item {
            let message = format!("`{}` is the error that came here", name.text);
            self.wrong_type(name.span, message, "use another name", "other = ...".to_owned());
            return StmtKind::Pass;
        }

        if matches!(self.vars[var].role, Role::Param(_)) {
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
        if let Some(Expr { kind: ExprKind::Local(var), .. }) = before.map(|before| before.place) {
            let variable = &self.vars[var];
            let looks = ty.foreign().is_some_and(|one| one.borrows);

            if variable.is_lent && matches!(variable.role, Role::Param(_)) {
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

        let is_with = self.is_only_held(&name.text, name.span.start, None);
        self.hides(
            name,
            (name.span.start, value.span.end),
            if is_with { "as other:" } else { "other = ..." },
        );
        let var = self.variable(&name.text, ty, Role::Local, name.span);

        let line = self.fill(name, var, value, true);
        self.name_var(name, var);
        line
    }

    /// Puts a value into the variable of a name.
    fn fill(&mut self, name: &tree::Name, var: VarId, value: Expr, is_first: bool) -> StmtKind {
        if !is_first {
            self.no_longer_lent(var, name, value.span.end);
        }
        self.holds_on(var, &value);
        self.list_origin(var, &value);
        self.work.remember(var, &value);

        if !is_first {
            // A worker owns the previous binding, not the value replacing it.
            if self.vars[var].ty.is_container() || matches!(self.vars[var].ty, Type::Class(..)) {
                self.state.sent.remove(&var);
            }
            self.invalidate_var(var);
        }

        StmtKind::Set { var, value, is_first }
    }

    /// The value a name gets. `wanted` is the type of the name, if it has one already.
    fn assigned(&mut self, name: &str, wanted: Option<&Type>, value: &tree::Expr) -> Expr {
        let Some(wanted) = wanted else {
            let made = self.assigned_untyped(name, value);
            // A new name keeps the returned width. Each read chooses its own conversion.
            return match made.kind {
                ExprKind::Widened(inner) if matches!(inner.kind, ExprKind::Rust(_)) => *inner,
                _ if unsigned_word(&made).is_some() => stored_numbers(made),
                _ => self.stored_default(made),
            };
        };

        let is_rebind = self.type_of_name(name).is_some();
        let before = self.found.len();
        let numbers = self.numbers;
        let value = self.expected(value, wanted, |given| numbers.mismatch(name, wanted, given));

        if is_rebind && self.found.len() == before + 1 {
            if let Some(last) = self.found.last_mut() {
                if last.repairs.is_empty() {
                    if let Some((_, given)) = last.message.rsplit_once("and this is ") {
                        let write = format!("{name}: {wanted} | {given} = ...");
                        *last = last.clone().or("use another name, or give the wider type", write);
                    }
                }
            }
        }

        self.callback_at(&value, wanted, Accepts::Name(name));
        value
    }
}
