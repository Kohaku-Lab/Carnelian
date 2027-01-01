//! Where a callback is received and which of its errors that place disallows.

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, ExprKind, Param};
use crate::source::Span;
use crate::types::{said, short, Signature, Type};

/// A callback error that can be explained once its destination is known.
pub struct CallbackIssue {
    pub at: usize,
    pub span: Span,
    pub errors: Vec<String>,
    pub inner: Option<String>,
    pub call: String,
}

/// The declaration that fixes the callback type, if it belongs to this file.
pub enum Accepts<'a> {
    Parameter(&'a str, &'a str, bool),
    Field(&'a str, &'a str, bool),
    Name(&'a str),
    Result,
    Item(bool),
}

impl Checker {
    /// Says that a named function fails in a way that its place does not allow.
    pub fn named_callback_error(&mut self, value: &Expr, sig: &Signature, wanted: &Signature) {
        let ExprKind::Local(var) = value.kind else { return };
        let name = &self.vars[var].name;
        let args = (1..=sig.takes.len()).map(|i| format!("arg{i}"));
        let args = args.collect::<Vec<_>>().join(", ");
        let space = if args.is_empty() { "" } else { " " };
        let call = format!("lambda{space}{args}: {name}({args})");

        let is_allowed = |error: &&String| wanted.raises.iter().any(|one| self.covers(one, error));
        let errors = sig.raises.iter().filter(|error| !is_allowed(error)).cloned().collect();
        let issue =
            CallbackIssue { at: self.found.len(), span: value.span, errors, call, inner: None };
        self.callback_issues.entry(value.span.start).or_default().push(issue);
    }

    /// The parameter or field whose type supplied the callback signature.
    pub fn callback_argument(
        &mut self,
        key: &(Option<String>, String),
        param: &Param,
        value: &Expr,
    ) {
        if self.callback_issues.is_empty() {
            return;
        }
        let name = &key.1;
        let here = param.span.is_some()
            && match &key.0 {
                Some(class) => self.classes.contains(class) && !class.contains("::"),
                None => self.heads.contains_key(name) && !name.contains("::"),
            };

        let place = if self.classes.contains(name) {
            Accepts::Field(short(name), &param.name, here)
        } else {
            Accepts::Parameter(short(name), &param.name, here)
        };
        let ty = match &value.ty {
            Type::Function(_) if !here => &value.ty,
            _ => &param.ty,
        };
        self.callback_at(value, ty, place);
    }

    /// Says what is wrong with a callback at the place that receives it.
    pub fn callback_at(&mut self, value: &Expr, ty: &Type, place: Accepts<'_>) {
        if self.callback_issues.is_empty() {
            return;
        }

        if let (Type::List(item), ExprKind::List(items)) = (ty.bare(), &value.kind) {
            for entry in items {
                let here = !matches!(
                    place,
                    Accepts::Parameter(_, _, false)
                        | Accepts::Field(_, _, false)
                        | Accepts::Item(false)
                );
                self.callback_at(entry, item, Accepts::Item(here));
            }
            return;
        }

        let Type::Function(sig) = ty.bare() else { return };
        let value = match &value.kind {
            ExprKind::Some(inner) => inner.as_ref(),
            _ => value,
        };
        let site = match &value.kind {
            ExprKind::Local(var) => self.vars[*var].site,
            _ => value.span.start,
        };

        let Some(issues) = self.callback_issues.remove(&site) else { return };
        let mut wider = (**sig).clone();
        for error in issues.iter().flat_map(|issue| &issue.errors) {
            if !wider.raises.contains(error) {
                wider.raises.push(error.clone());
            }
        }

        let function = self.inside.last().unwrap_or(&self.at.1);
        for missing in issues {
            if missing.errors.iter().all(|e| sig.raises.contains(e)) {
                continue;
            }
            if let Some(wrong) = self.found.get_mut(missing.at).filter(|d| d.span == missing.span) {
                *wrong = place.explain(sig, &wider, &missing, function);
            }
        }
    }
}

impl Accepts<'_> {
    /// The message for it: the type to change, or what to write instead.
    fn explain(
        &self,
        sig: &Signature,
        wider: &Signature,
        missing: &CallbackIssue,
        function: &str,
    ) -> Diagnostic {
        let name = said(&missing.errors[0]);
        let grouped = if wider.raises.len() > 1 { format!("({wider})") } else { wider.to_string() };

        let (who, change) = match self {
            Self::Parameter(f, p, here) => {
                (format!("`{f}` takes"), here.then(|| format!("{p}: {grouped}")))
            }
            Self::Field(c, p, here) => {
                (format!("`{c}.{p}` holds"), here.then(|| format!("{p}: {wider}")))
            }

            Self::Name(n) => (format!("`{n}` holds"), Some(format!("{n}: {wider}"))),
            Self::Result => (format!("`{function}` returns"), Some(format!("-> ({wider})"))),
            Self::Item(here) => {
                ("this list holds".to_owned(), here.then(|| format!("list[{grouped}]")))
            }
        };

        let why = match sig.raises.is_empty() {
            true => "raises nothing".to_owned(),
            false => format!("does not allow `{name}`"),
        };
        let message = format!("{who} `{sig}`, which {why}; this function may raise `{name}`");
        let mut wrong = Diagnostic::new(Kind::Error, missing.span, message);

        if let Some(write) = change {
            wrong = wrong.or("let it raise", write);
            if let Some(inner) = &missing.inner {
                let errors: Vec<_> = wider.raises.iter().map(|s| said(s)).collect();
                wrong = wrong.or(
                    format!("also declare the errors on `{inner}`"),
                    format!("raise {}", errors.join(", ")),
                );
            }
        }

        wrong.or("handle it in the function", format!("{} or stop", missing.call))
    }
}
