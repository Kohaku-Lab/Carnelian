//! Which argument is for which parameter.

use crate::check::checker::{Checker, Head};
use crate::check::declarations::{with_types, Choice};
use crate::check::values::{fitted, opened};
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Mode, Param, Role, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::{short, Type};

/// What a call is given.
pub struct Given {
    /// A value for each parameter, in the order of these.
    pub args: Vec<Expr>,
    /// The places of those that the call leaves out.
    pub left_out: Vec<usize>,
    /// The variables that have to get their values before.
    pub waiting: Vec<(VarId, Expr)>,
    /// What the function takes and gives in this call, and what its open types are.
    pub head: Head,
    pub types: Vec<Type>,
}

impl Checker {
    /// What a call of `head` is given, which also tells what its open types are.
    pub(super) fn fixed_args(
        &mut self,
        key: &(Option<String>, String),
        head: &Head,
        mut choice: Choice,
        args: &[tree::Arg],
        span: Span,
    ) -> Given {
        let name = match key.0.as_ref().filter(|of| self.enums.contains_key(*of)) {
            Some(of) => format!("{}.{}", short(of), key.1),
            None => short(&key.1).to_owned(),
        };
        let name = name.as_str();
        let mut given: Vec<Option<Expr>> = vec![None; head.params.len()];
        let mut has_place = true;
        let mut order = Vec::new();

        // The arguments, each at the place of its parameter.
        // What says nothing about the open types is read behind what does.
        let is_open = !choice.names.is_empty();
        let mut all: Vec<(usize, &tree::Arg)> = args.iter().enumerate().collect();
        all.sort_by_key(|(_, arg)| {
            is_open && (says_no_type(&arg.value) || self.is_untold(&arg.value))
        });

        for (written, arg) in all {
            let Some(at) = self.param_of(key, name, head, written, arg) else {
                self.value(&arg.value);
                has_place &= arg.name.is_none();
                continue;
            };

            let param = &head.params[at];
            let value = self.argument(key, param, &mut choice, &arg.value);
            order.push((written, at));
            if given[at].replace(value).is_some() {
                has_place = false;
                let message = format!("`{}` is given twice", param.name);
                self.wrong(Kind::Type, arg.value.span, message);
            }
        }

        order.sort_unstable();
        let order: Vec<usize> = order.into_iter().map(|(_, at)| at).collect();
        if has_place {
            self.right_count(name, head, args.len(), &given, span);
        }
        let is_whole = has_place && missing(head, &given).is_empty();
        let head = match is_whole {
            true => self.chosen_head(key, head, &mut choice, span),
            false => with_types(head, &choice.chosen),
        };

        let left_out = (0..given.len()).filter(|at| given[*at].is_none()).collect();
        let mut complete = self.with_defaults(&head, given, span);
        let waiting = match head.params.iter().any(|p| p.passing.collects()) {
            true => self.packed_order(&head, args, &mut complete),
            false => self.waiting(&head, &order, &mut complete),
        };

        let types = choice.names.iter().filter_map(|name| choice.chosen.get(name).cloned());
        Given { args: complete, left_out, waiting, head, types: types.collect() }
    }

    /// The value for a parameter, as the call gives it.
    fn argument(
        &mut self,
        key: &(Option<String>, String),
        param: &Param,
        choice: &mut Choice,
        arg: &tree::Expr,
    ) -> Expr {
        if let tree::ExprKind::Generator(_) = arg.kind {
            let message = "this is only gone through once, and here a list is needed".to_owned();
            let write = format!("[{}]", write_value(arg));
            self.wrong_type(arg.span, message, "make it one", write);
            return self.broken_at(arg.span);
        }

        // What it is tells the open types that nothing before it told.
        let wanted = param.ty.with(&choice.chosen);
        if let Type::Function(one) = &wanted {
            let takes = one.takes.iter().map(|one| match choice.knows(&one.ty) {
                true => one.ty.clone(),
                false => Type::Broken,
            });
            self.tell(arg, &takes.collect::<Vec<Type>>());
        }

        let value = match choice.knows(&wanted) {
            true => self.expected(arg, &wanted, |given| {
                format!("`{}` is {wanted}, and this is {given}", param.name)
            }),
            false => self.telling(param, wanted, choice, arg),
        };
        self.passed(key, param, value, arg)
    }

    /// An argument that tells what the open types in `wanted` are.
    fn telling(
        &mut self,
        param: &Param,
        mut wanted: Type,
        choice: &mut Choice,
        arg: &tree::Expr,
    ) -> Expr {
        let guide = needs_guide(arg).then(|| wanted.clone());
        let value = self.value_as(arg, guide.as_ref());
        wanted.learn(&value.ty, &choice.names, &mut choice.chosen);
        wanted = wanted.with(&choice.chosen);

        let value = self.as_function(fitted(self.as_any(value, &wanted), &wanted), &wanted);
        if !wanted.takes(&value.ty) {
            let message = format!("`{}` is {wanted}, and this is {}", param.name, value.ty);
            self.wrong(Kind::Type, value.span, message);
        }
        value
    }

    /// A value in the way that a parameter takes it.
    fn passed(
        &mut self,
        key: &(Option<String>, String),
        param: &Param,
        value: Expr,
        arg: &tree::Expr,
    ) -> Expr {
        // What is changed is the value itself, whichever of several types it has.
        let value = match value.kind {
            ExprKind::AsAny(inner) if param.mode == Mode::Mutable => *inner,
            kind => Expr { kind, ..value },
        };
        let (ty, span) = (value.ty.clone(), value.span);
        let kind = match param.mode {
            Mode::Read => return opened(value, param.is_open, matches!(param.ty, Type::Maybe(_))),
            Mode::Take => {
                self.hands_on(&value, span.end);
                ExprKind::Give(Box::new(value))
            }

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

    /// Preserves the order of effects across named arguments.
    fn waiting(&mut self, head: &Head, order: &[usize], args: &mut [Expr]) -> Vec<(VarId, Expr)> {
        let is_active = |arg: &Expr| !matches!(arg.kind, ExprKind::Lend(_)) && arg.does_something();
        let active: Vec<_> = order.iter().copied().filter(|at| is_active(&args[*at])).collect();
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
        key: &(Option<String>, String),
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
            if self.refused_class_const_arg(&key.1, function, head, name) {
                return None;
            }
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

/// Whether a value alone does not tell its type: a `lambda`, `None`, and what is empty.
pub fn says_no_type(value: &tree::Expr) -> bool {
    match &value.kind {
        tree::ExprKind::Lambda(_) | tree::ExprKind::None => true,
        tree::ExprKind::List(items) => items.is_empty(),
        tree::ExprKind::Dict(entries) => entries.is_empty(),
        _ => false,
    }
}

/// Whether a value has to know what is wanted to be read at all: a `lambda`, and `()`.
fn needs_guide(value: &tree::Expr) -> bool {
    matches!(&value.kind, tree::ExprKind::Lambda(_))
        || matches!(&value.kind, tree::ExprKind::Tuple(parts) if parts.is_empty())
}
