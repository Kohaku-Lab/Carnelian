//! Earlier failures carried by an error raised during cleanup.

use crate::form::plain::flow::Frame;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::program::Exit;
use crate::steps::{Slot, Way};

impl Plain<'_> {
    /// Whether a handler lies inside this cleanup.
    pub(in crate::form::plain::flow) fn caught_inside(&self, exit: Exit) -> bool {
        let Exit::Try(number) = exit else { return false };
        self.frames[self.closing_at.min(self.frames.len())..]
            .iter()
            .any(|f| matches!(f, Frame::Catch(n) if *n == number))
    }

    /// Attach the pending error only when this error actually leaves the cleanup.
    pub(in crate::form::plain::flow) fn replaces(&self, to: Way, slot: Slot, value: Expr) -> Expr {
        let Some((Way::Failed(_) | Way::Cancelled, Some((previous, old)))) = &self.departing else {
            return value;
        };
        let Way::Failed(exit) = to else { return value };
        if self.caught_inside(exit) {
            return value;
        }

        if self.selected.is_none() {
            if let Some(history) = self.direct_history(slot, *previous, old) {
                return value.method("__during", vec![history, Expr::Bool(false)]);
            }
        }

        let original = old.clone();
        let old = "__earlier";
        let saved = "__later";
        let local = |name: &str| self.program.causes.local.contains_key(name);

        let put = |name: &str, new: &str| {
            let previous = match &self.selected {
                Some(which) => self.prior(which, old, local(name)),
                None => self.by_error(*previous, old, |which, before| {
                    self.prior(which, before, local(name))
                }),
            };
            attach(name, new, &previous, false)
        };

        self.replace_variant(slot, saved, put, value, original)
    }

    /// A multi-error result keeps its original case after the cleanup.
    fn replace_variant(
        &self,
        slot: Slot,
        saved: &str,
        put: impl Fn(&str, &str) -> String,
        value: Expr,
        original: Expr,
    ) -> Expr {
        let key = self.raised_by.get(&slot).filter(|_| self.errors_in(slot).len() > 1);
        let text = if let Some(key) = key {
            let arms = self
                .cases_of(key)
                .into_iter()
                .map(|(name, case)| {
                    let made = put(&name, "cleanup_error");
                    format!("{case}(cleanup_error) => {case}({made})")
                })
                .collect::<Vec<_>>();

            format!("match {saved} {{ {} }}", arms.join(", "))
        } else {
            self.by_error(slot, saved, put)
        };

        Expr::Written(vec![
            Ok(format!("{{ let {saved} = ")),
            Err(value),
            Ok("; let __earlier = ".to_owned()),
            Err(original),
            Ok(format!("; {text} }}")),
        ])
    }

    /// Two concrete errors with the same kind of history need no conversion.
    fn direct_history(&self, slot: Slot, previous: Slot, old: &Expr) -> Option<Expr> {
        let newer = self.errors_in(slot);
        let older = self.errors_in(previous);
        let ([name], [first]) = (newer.as_slice(), older.as_slice()) else { return None };
        let causes = &self.program.causes;
        if name == "IoError"
            || first == "ParseError"
            || !causes.edges.contains_key(first)
            || causes.local.contains_key(first) != causes.local.contains_key(name)
        {
            return None;
        }

        let ty = self.errors.type_of(self.program, first);
        Some(Expr::call(&format!("{ty}::__history"), old.clone()))
    }

    /// A replacement of the same type can go on through the same remaining cleanups.
    pub(in crate::form::plain::flow) fn joins_failure(
        &mut self,
        to: Way,
        slot: Slot,
    ) -> Option<String> {
        let (outer, Some((previous, _))) = self.departing.as_ref()? else { return None };
        if *outer != to
            || self.frames.len() != self.closing_at
            || self.selected.is_some()
            || !matches!(to, Way::Failed(_) | Way::Cancelled)
        {
            return None;
        }
        let errors = self.errors_in(slot);
        if errors.len() != 1 || errors != self.errors_in(*previous) {
            return None;
        }

        let label = format!("replaced{}", self.closing_at);
        self.labels.insert(label.clone());
        Some(label)
    }

    /// The current failure after this cleanup, replaced only if the cleanup failed.
    pub(in crate::form::plain::flow) fn after_close(
        &mut self,
        ends: bool,
        value: &mut Option<Expr>,
        lines: &mut Vec<Stmt>,
        body: Vec<Stmt>,
    ) -> bool {
        let label = format!("replaced{}", self.closing_at);
        if !self.labels.remove(&label) {
            lines.extend(body);
            return ends;
        }

        let end = if ends { None } else { value.take().map(Box::new) };
        let next = Expr::Labelled { label, body, end };
        let name = self.names.fresh("failure");
        let kind =
            StmtKind::Let { mutable: false, name: name.clone(), ty: None, value: Some(next) };
        lines.push(self.at_hand(kind));
        *value = Some(Expr::Name(name));
        false
    }

    /// A value computed for the actual variant of a single or multiple failure.
    pub(in crate::form::plain) fn by_error(
        &self,
        slot: Slot,
        name: &str,
        f: impl Fn(&str, &str) -> String,
    ) -> String {
        if let [one] = self.errors_in(slot).as_slice() {
            return f(one, name);
        }
        let Some(key) = self.raised_by.get(&slot) else { return name.to_owned() };
        let cases = self.cases_of(key);
        let arms = cases
            .iter()
            .map(|(one, case)| {
                let value = f(one, "prior_error");
                format!("{case}(prior_error) => {value}")
            })
            .collect::<Vec<_>>();
        format!("match {name} {{ {} }}", arms.join(", "))
    }

    /// A flat, ordered list containing the older error followed by its earlier errors.
    pub(in crate::form::plain) fn prior(&self, which: &str, before: &str, local: bool) -> String {
        let causes = &self.program.causes;
        let own = causes.edges.contains_key(which) || which == "ParseError";
        let portable =
            !causes.local.contains_key(which) && (own || causes.portable.contains(which));

        if own && which != "ParseError" && (local || portable) {
            let history = format!("{before}.__history()");
            return if local && portable {
                format!("{history}.into_iter().map(crn::LocalPrior::Portable).collect::<Vec<_>>()")
            } else {
                history
            };
        }

        let rest = match which {
            "IoError" => format!("crn::io_previous(&{before})"),
            _ if own => format!("{before}.__prior()"),
            _ => "&[]".to_owned(),
        };

        if local {
            let rest = if portable {
                format!("{rest}.iter().cloned().map(crn::LocalPrior::Portable).collect::<Vec<_>>()")
            } else {
                format!("({rest}).to_vec()")
            };
            let first = format!("crn::LocalPrior::Local(std::rc::Rc::new({before}))");
            return format!("{{ let mut prior = {rest}; prior.insert(0, {first}); prior }}");
        }
        if !portable {
            return format!("vec![std::sync::Arc::new(crn::Recorded({which:?}, {before}.to_string())) as crn::Prior]");
        }
        format!("{{ let mut prior = ({rest}).to_vec(); prior.insert(0, std::sync::Arc::new({before}) as crn::Prior); prior }}")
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
        _ => format!("{error}.__during({earlier}, {append})"),
    }
}
