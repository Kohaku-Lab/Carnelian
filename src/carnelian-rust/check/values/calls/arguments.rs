//! Which argument is for which parameter.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Mode, Param, Role, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::short;

impl Checker {
    /// A value for each parameter of `head`, in their order, and the variables that have to get
    /// theirs before.
    pub fn arguments(
        &mut self,
        key: &(Option<String>, String),
        head: &Head,
        args: &[tree::Arg],
        span: Span,
    ) -> (Vec<Expr>, Vec<(VarId, Expr)>) {
        let name = match key.0.as_ref().filter(|of| self.enums.contains_key(*of)) {
            Some(of) => format!("{}.{}", short(of), key.1),
            None => short(&key.1).to_owned(),
        };
        let name = name.as_str();
        let mut given: Vec<Option<Expr>> = vec![None; head.params.len()];
        let mut has_place = true;
        let mut order = Vec::new();

        // The arguments, each at the place of its parameter.
        for (at, arg) in args.iter().enumerate() {
            let Some(at) = self.param_of(name, head, at, arg) else {
                self.value(&arg.value);
                has_place &= arg.name.is_none();
                continue;
            };

            let param = &head.params[at];
            let value = self.argument(key, param, &arg.value);
            order.push(at);
            if given[at].replace(value).is_some() {
                has_place = false;
                let message = format!("`{}` is given twice", param.name);
                self.wrong(Kind::Type, arg.value.span, message);
            }
        }

        if has_place {
            self.right_count(name, head, args.len(), &given, span);
        }
        let mut args = self.with_defaults(head, given, span);
        let waiting = self.waiting(head, &order, &mut args);
        (args, waiting)
    }

    /// The value for a parameter, as the call gives it.
    fn argument(
        &mut self,
        key: &(Option<String>, String),
        param: &Param,
        arg: &tree::Expr,
    ) -> Expr {
        if let tree::ExprKind::Generator(_) = arg.kind {
            let message = "this is only gone through once, and here a list is needed".to_owned();
            let write = format!("[{}]", write_value(arg));
            self.wrong_type(arg.span, message, "make it one", write);
            return self.broken_at(arg.span);
        }

        let value = self.expected(arg, &param.ty, |given| {
            format!("`{}` is {}, and this is {given}", param.name, param.ty)
        });
        let (ty, span) = (value.ty.clone(), value.span);

        let kind = match param.mode {
            Mode::Read => return value,
            Mode::Take => ExprKind::Give(Box::new(value)),
            Mode::Mutable => {
                if !self.need_place(&value) {
                    return self.broken_at(span);
                }
                self.change_by_call(key, &value, &write_value(arg), span);
                ExprKind::Lend(Box::new(value))
            }
        };
        Expr { kind, ty, span }
    }

    /// Takes out the arguments that have to be worked out before the call, because `order`, the
    /// one they were written in, is not that of the parameters.
    fn waiting(&mut self, head: &Head, order: &[usize], args: &mut [Expr]) -> Vec<(VarId, Expr)> {
        let is_active = |arg: &Expr| !matches!(arg.kind, ExprKind::Lend(_)) && arg.does_something();
        let active = order.iter().filter(|at| is_active(&args[**at]));
        let active: Vec<usize> = active.copied().collect();
        if active.is_sorted() {
            return Vec::new();
        }

        let mut waiting = Vec::new();
        for at in active {
            let is_given = matches!(args[at].kind, ExprKind::Give(_));
            let (ty, span) = (args[at].ty.clone(), args[at].span);
            let value = match std::mem::replace(&mut args[at].kind, ExprKind::Broken) {
                ExprKind::Give(inner) => *inner,
                kind => Expr { kind, ty: ty.clone(), span },
            };

            let name = &head.params[at].name;
            let var = self.variable(name, ty.clone(), Role::Waiting, span);
            self.land(var, &value);
            waiting.push((var, value));

            let local = self.local(var, span);
            args[at] = match is_given {
                true => Expr { kind: ExprKind::Give(Box::new(local)), ty, span },
                false => local,
            };
        }
        waiting
    }

    /// The place of the parameter that an argument is for.
    fn param_of(
        &mut self,
        function: &str,
        head: &Head,
        at: usize,
        arg: &tree::Arg,
    ) -> Option<usize> {
        let Some(name) = &arg.name else {
            return (at < head.params.len()).then_some(at);
        };

        let found = head.params.iter().position(|param| param.name == name.text);
        if found.is_none() {
            let known = head.params.iter().map(|param| param.name.as_str());
            let message = format!("`{function}` takes no `{}`", name.text);
            self.unknown(name.span, message, &name.text, known);
        }
        found
    }

    /// Checks that a call gives every value that is needed, and no more.
    fn right_count(
        &mut self,
        name: &str,
        head: &Head,
        count: usize,
        given: &[Option<Expr>],
        span: Span,
    ) {
        let missing = missing(head, given);
        let message = if !missing.is_empty() {
            format!("`{name}` also needs {}", missing.join(" and "))
        } else if count > head.params.len() {
            format!("`{name}` takes {}, and gets {}", many(head.params.len()), many(count))
        } else {
            return;
        };

        let takes = format!("{name}({})", head.written.join(", "));
        self.wrong_type(span, message, "what it takes", takes);
    }

    /// The values, with the default where none is given.
    fn with_defaults(&self, head: &Head, given: Vec<Option<Expr>>, span: Span) -> Vec<Expr> {
        let params = head.params.iter().zip(given);
        params
            .map(|(param, value)| {
                value.or_else(|| param.default.as_ref().map(|default| default.value.clone()))
            })
            .map(|value| value.unwrap_or_else(|| self.broken_at(span)))
            .collect()
    }
}

/// The names of the parameters that have no value and need one.
fn missing(head: &Head, given: &[Option<Expr>]) -> Vec<String> {
    let params = head.params.iter().zip(given);
    params
        .filter(|(param, value)| value.is_none() && param.default.is_none())
        .map(|(param, _)| format!("`{}`", param.name))
        .collect()
}

/// How many values, in words.
pub fn many(count: usize) -> String {
    match count {
        0 => "nothing".to_owned(),
        1 => "1 value".to_owned(),
        _ => format!("{count} values"),
    }
}
