//! Which argument is for which parameter.

use crate::check::checker::{Checker, Head};
use crate::check::declarations::{with_types, Choice};
use crate::check::values::calls::counts::{missing, says_no_type};
use crate::check::values::calls::packing::snapshot;
use crate::check::values::opened;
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
            is_open
                && (says_no_type(&arg.value)
                    || self.is_untold(&arg.value)
                    || self.is_unbound_callable(&arg.value))
        });

        for (written, arg) in all {
            let Some(at) = self.param_of(key, name, head, written, arg) else {
                self.value(&arg.value);
                has_place &= arg.name.is_none();
                continue;
            };

            let param = &head.params[at];
            let before = self.found.len();
            let value = self.argument(key, param, &mut choice, &arg.value);
            if let Some(cause) = head.taken_by.get(&at) {
                self.forwarded_original(&value, before, cause);
            }
            self.callback_argument(key, param, &value);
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

        let left_out: Vec<_> = (0..given.len()).filter(|at| given[*at].is_none()).collect();
        let mut complete = self.with_defaults(&head, given, span);
        let waiting = match head.params.iter().any(|p| p.passing.collects()) {
            true => self.packed_order(&head, args, &mut complete, &left_out),
            false => {
                let mut order = order;
                order.extend(left_out.iter().filter(|at| complete[**at].does_something()));
                self.waiting(&head, &order, &mut complete)
            }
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
        if matches!(arg.kind, tree::ExprKind::Generator(_)) && matches!(param.ty, Type::List(_)) {
            let message = "this is only gone through once, and here a list is needed".to_owned();
            let write = format!("[{}]", write_value(arg));
            self.wrong_type(arg.span, message, "make it one", write);
            return self.broken_at(arg.span);
        }

        let wanted = param.ty.with(&choice.chosen);
        if key.1.starts_with("__crn_std::itertools::") && matches!(param.ty, Type::Iterator(_)) {
            choice.input = Some(Box::new(self.iterator_input(&key.1, arg, &wanted, choice)));
        } else if let Some(value) = self.range_argument(arg, &wanted, choice) {
            return self.passed(key, param, value, arg);
        }

        if let Type::Function(one) = &wanted {
            let takes = one.takes.iter().map(|one| match choice.knows(&one.ty) {
                true => one.ty.clone(),
                false => Type::Broken,
            });
            self.tell(arg, &takes.collect::<Vec<Type>>());
        }

        if let Type::Param(one) = &param.ty {
            self.is_source = choice.equations.iter().any(|bound| {
                one.name.strip_prefix('~') == Some(&bound.name)
                    && bound.equalities.iter().any(|eq| eq.owner == "std::iter::Iterator")
            });
        }

        let numbers = self.numbers;
        let checked = choice.input.as_ref().is_some_and(|e| e.span == arg.span);

        let value = match choice.knows(&wanted) && !checked {
            true => self.expected_argument(arg, &wanted, param.is_view, |given| {
                if param.mode == Mode::Mutable && *given == Type::Str
                    && wanted.foreign().is_some_and(|one| one.path == "std::string::String") {
                    let name = arg.name().unwrap_or("body");
                    return format!("a str cannot change; use `from rust.std.string import String`, `{name} = String()`, then `str({name})` to read it");
                }
                numbers.mismatch(&param.name, &wanted, given)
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
        let guide =
            (needs_guide(arg) || matches!(&wanted, Type::Function(_))).then(|| wanted.clone());
        let checked = choice.input.take_if(|e| e.span == arg.span);
        let value = checked.map_or_else(|| self.value_as(arg, guide.as_ref()), |e| *e);
        wanted.learn(&value.ty, &choice.names, &mut choice.chosen);
        wanted = wanted.with(&choice.chosen);

        let value = self.fit(value, &wanted);
        if !wanted.takes(&value.ty) {
            let message = self.numbers.mismatch(&param.name, &wanted, &value.ty);
            self.wrong(Kind::Type, value.span, message);
        }
        value
    }

    /// A value in the way that a parameter takes it.
    pub(in crate::check::values) fn passed(
        &mut self,
        _key: &(Option<String>, String),
        param: &Param,
        value: Expr,
        _arg: &tree::Expr,
    ) -> Expr {
        if param.mode != Mode::Mutable {
            return self.passed_value(param, value);
        }

        // What is changed is the value itself, whichever of several types it has.
        let place = Self::template_place(&value).unwrap_or(&value).itself();
        let progress = matches!(value.ty, Type::Iterator(_))
            && (matches!(_arg.kind, tree::ExprKind::Generator(_))
                || _key.1.starts_with("__crn_std::itertools::") && value.is_temporary());
        let is_none = matches!(place.kind, ExprKind::Nothing);
        if !progress && !is_none && !self.need_place(place) {
            return self.broken_at(value.span);
        }
        if !is_none {
            self.change_by_call(place, value.span);
        }

        let (ty, span) = (value.ty.clone(), value.span);
        let value = self.passed_value(param, value);
        Expr { kind: ExprKind::Lend(Box::new(value)), ty, span }
    }

    /// How a parameter receives a value, whether written or supplied by its default.
    pub(in crate::check::values) fn passed_value(&mut self, param: &Param, value: Expr) -> Expr {
        let (ty, span) = (value.ty.clone(), value.span);
        let kind = match param.mode {
            Mode::Take => {
                let value = value.whole_option();
                self.hands_on(&value, span.end);
                match param.ty.can_be_own() {
                    true => ExprKind::Own(Box::new(value)),
                    false => ExprKind::Give(Box::new(value)),
                }
            }

            _ if param.is_view => {
                let optional = matches!(param.ty, Type::Maybe(_));
                ExprKind::View(Box::new(opened(value, param.is_open, optional)))
            }
            Mode::Mutable => return value,
            Mode::Read => return opened(value, param.is_open, matches!(param.ty, Type::Maybe(_))),
        };
        Expr { kind, ty, span }
    }

    /// Preserves the order of effects across named arguments.
    fn waiting(&mut self, head: &Head, order: &[usize], args: &mut [Expr]) -> Vec<(VarId, Expr)> {
        let is_active = |arg: &Expr| match &arg.kind {
            ExprKind::Lend(inner) => matches!(arg.ty, Type::Iterator(_)) && inner.may_act_or_stop(),
            ExprKind::Closure(_) => false,
            _ => arg.may_act_or_stop(),
        };
        let active: Vec<_> = order.iter().copied().filter(|at| is_active(&args[*at])).collect();
        if active.is_sorted() {
            return Vec::new();
        }

        active
            .into_iter()
            .map(|at| self.save_argument(&head.params[at].name, &mut args[at], false))
            .collect()
    }

    /// Saves the argument's value in source order, leaving the loan or transfer at the call.
    pub(super) fn save_argument(&mut self, id: &str, arg: &mut Expr, read: bool) -> (VarId, Expr) {
        let value = match &mut arg.kind {
            ExprKind::Lend(inner) if matches!(arg.ty, Type::Iterator(_)) => inner.as_mut(),
            ExprKind::Give(inner) | ExprKind::Own(inner) | ExprKind::View(inner) => inner.as_mut(),
            _ => arg,
        };
        let var = self.variable(id, value.ty.clone(), Role::Waiting, value.span);
        let value = std::mem::replace(value, self.local(var, value.span));
        let value = if read { snapshot(value) } else { value };
        (var, value)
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
}

/// Whether a value has to know what is wanted to be read at all: a `lambda`, and `()`.
fn needs_guide(value: &tree::Expr) -> bool {
    matches!(&value.kind, tree::ExprKind::Lambda(_))
        || matches!(&value.kind, tree::ExprKind::Tuple(parts) if parts.is_empty())
}
