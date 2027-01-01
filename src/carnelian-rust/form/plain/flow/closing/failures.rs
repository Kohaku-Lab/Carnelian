//! Earlier failures carried by an error raised during cleanup.

use crate::form::plain::flow::closing::scopes::condition;
use crate::form::plain::flow::closing::{Exits, Route};
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::steps::{Slot, Way};

impl Plain<'_> {
    /// What leaves a scope whose closing lines fail.
    pub(in crate::form::plain::flow) fn replacing(
        &mut self,
        exits: &Exits,
        route: &Route,
        value: Option<Expr>,
    ) -> Vec<Stmt> {
        let mut lines = Vec::new();
        let mut next = value;
        let known = route.known.as_deref();
        let cancelled = condition(exits, |r| r.to == Way::Cancelled);
        let end = match cancelled {
            Expr::Bool(true) => Way::Cancelled,
            _ => route.to,
        };

        if !matches!(cancelled, Expr::Bool(_)) {
            let name = self.names.fresh("cancelled");
            lines.push(self.at_hand(StmtKind::Let {
                mutable: false,
                name: name.clone(),
                ty: None,
                value: Some(cancelled.clone()),
            }));

            let closing = self.names.fresh("closing");
            let value = next.map(|value| self.combined(exits, route, value));
            lines.push(self.at_hand(StmtKind::Let {
                name: closing.clone(),
                mutable: false,
                ty: None,
                value,
            }));

            let error = Some(Expr::name(&closing));
            let body = self.deliver(Way::Cancelled, route.slot, error.clone(), known);
            lines.push(self.at_hand(StmtKind::If {
                condition: Expr::name(&name),
                body,
                otherwise: vec![],
            }));
            next = error;
        } else {
            next = next.map(|value| self.combined(exits, route, value));
        }
        lines.extend(self.deliver(end, route.slot, next, known));
        lines
    }

    /// The error of the closing lines, with the one that was under way.
    fn combined(&self, exits: &Exits, new: &Route, value: Expr) -> Expr {
        if exits.routes.iter().all(|r| r.errors.is_empty()) {
            return value;
        }

        let mut cases = Vec::new();
        for (i, old) in exits.routes.iter().enumerate() {
            if old.errors.is_empty() {
                continue;
            }
            let before = if exits.direct { "prior" } else { "earlier" };

            let joined = |which: &str, later: &str| {
                let join = |first: &str, old: &str| self.join_errors(which, later, first, old);
                self.concrete(old, before, join, false)
            };
            let join = self.concrete(new, "closing", joined, true);

            if exits.direct {
                return self.with_closing(exits, value, join);
            }
            cases.push(format!("{}(earlier) => {join}", exits.path(i)));
        }

        if exits.through || cases.len() < exits.routes.len() {
            cases.push("_ => closing".into());
        }
        self.with_closing(exits, value, format!("match prior {{ {} }}", cases.join(", ")))
    }

    /// A value that names the new error `closing`, and what was under way `prior`.
    fn with_closing(&self, exits: &Exits, value: Expr, expression: String) -> Expr {
        Expr::Written(vec![
            Ok("{ let closing = ".into()),
            Err(value),
            Ok("; let prior = ".into()),
            Err(Expr::name(&exits.left)),
            Ok(format!("; {expression} }}")),
        ])
    }

    /// The concrete type of each error, optionally repacked in the same result variant.
    pub(super) fn concrete(
        &self,
        route: &Route,
        name: &str,
        f: impl Fn(&str, &str) -> String,
        pack: bool,
    ) -> String {
        if let [one] = route.errors.as_slice() {
            return f(one, name);
        }
        let Some(key) = &route.source else { return name.to_owned() };
        let cases = self.cases_of(key);
        let payload = if pack { "new_error" } else { "prior_error" };
        let arms = cases
            .iter()
            .map(|(one, case)| {
                let value = f(one, payload);
                let result = if pack { format!("{case}({value})") } else { value };
                format!("{case}({payload}) => {result}")
            })
            .collect::<Vec<_>>();
        format!("match {name} {{ {} }}", arms.join(", "))
    }

    /// A value computed for the actual variant of a single or multiple failure.
    pub(in crate::form::plain) fn by_error(
        &self,
        slot: Slot,
        name: &str,
        f: impl Fn(&str, &str) -> String,
    ) -> String {
        let route = Route {
            to: Way::Cancelled,
            slot: Some(slot),
            known: None,
            errors: self.errors_in(slot),
            source: self.raised_by.get(&slot).cloned(),
        };
        self.concrete(&route, name, f, false)
    }

    /// The cleanup error with the earlier failure and all its predecessors.
    fn join_errors(&self, which: &str, new: &str, first: &str, old: &str) -> String {
        if self.portable_history(which) && self.portable_history(first) {
            return format!("crn::during({new}, {old})");
        }
        let local = self.program.causes.local.contains_key(which);
        let prior = self.prior(first, old, local);
        attach(which, new, &prior, false)
    }

    /// The standard errors and user classes that can keep their concrete Rust values.
    pub(super) fn portable_history(&self, name: &str) -> bool {
        name == "IoError"
            || (name != "ParseError"
                && self.program.causes.edges.contains_key(name)
                && !self.program.causes.local.contains_key(name))
    }

    /// A flat, ordered list containing the older error followed by its earlier errors.
    pub(in crate::form::plain) fn prior(&self, which: &str, before: &str, local: bool) -> String {
        let causes = &self.program.causes;
        let own = causes.edges.contains_key(which) || which == "ParseError";
        let portable =
            !causes.local.contains_key(which) && (own || causes.portable.contains(which));
        if own && which != "ParseError" && (local || portable) {
            let history = format!("{before}.__history()");
            if crate::types::builtins::family(which).is_some() {
                return format!("{history}.into_iter().map(|e| match e {{ Ok(e) => crn::LocalPrior::Local(e), Err(e) => crn::LocalPrior::Portable(e) }}).collect::<Vec<_>>()");
            }
            return if local && portable {
                format!("{history}.into_iter().map(crn::LocalPrior::Portable).collect::<Vec<_>>()")
            } else {
                history
            };
        }

        if !local && !portable {
            return format!("vec![std::sync::Arc::new(crn::Recorded({which:?}, {before}.to_string())) as crn::Prior]");
        }
        let first = if local {
            format!("crn::LocalPrior::Local(std::rc::Rc::new({before}))")
        } else {
            format!("std::sync::Arc::new({before}) as crn::Prior")
        };

        let rest = match which {
            "IoError" => format!("crn::io_previous(&{before})"),
            "ParseError" if self.program.needs.parse_history => format!("{before}.__prior()"),
            _ => return format!("vec![{first}]"),
        };
        let convert = if local && portable { ".map(crn::LocalPrior::Portable)" } else { "" };
        format!("{{ let mut prior = {rest}.iter().cloned(){convert}.collect::<Vec<_>>(); prior.insert(0, {first}); prior }}")
    }
}

/// The same error, with earlier failures before or after those it already had.
pub(in crate::form::plain) fn attach(
    name: &str,
    error: &str,
    earlier: &str,
    append: bool,
) -> String {
    match name {
        "IoError" => format!("crn::io_failed({error}, {earlier}, {append})"),
        _ if crate::types::builtins::family(name).is_some() => {
            let convert = "|e| match e { crn::LocalPrior::Local(e) => Ok(e), crn::LocalPrior::Portable(e) => Err(e) }";
            format!("{error}.__during(({earlier}).into_iter().map({convert}).collect(), {append})")
        }
        _ => format!("{error}.__during({earlier}, {append})"),
    }
}
