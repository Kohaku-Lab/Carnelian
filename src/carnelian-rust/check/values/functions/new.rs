//! A new function that looks at the names around it.

use std::collections::BTreeSet;

use crate::check::checker::Checker;
use crate::check::failing::{Catching, Caught};
use crate::check::flow::Loop;
use crate::check::values::FirstLine;
use crate::check::values::Frame;
use crate::diagnostics::Kind;
use crate::program::{Closure, Expr, ExprKind, Mode, Role, Stmt, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::{Signature, Taken, Type};

/// What goes on around a function in another one.
struct Around {
    tries: Vec<Catching>,
    loops: Vec<Loop>,
    caught: Vec<Caught>,
    rescues: Vec<Frame>,
    raises: Vec<String>,
    at: (Option<String>, String),
    sealed: Option<usize>,
    depth: usize,
    first_line: Option<FirstLine>,
}

/// The context supplies types but cannot grant permission to write on its own.
pub(super) fn lambda_params(lambda: &tree::Lambda, wanted: &Signature) -> Vec<(tree::Name, Taken)> {
    lambda
        .params
        .iter()
        .zip(&wanted.takes)
        .map(|(p, taken)| {
            let mutable = p.mode == Mode::Mutable;
            (p.name.clone(), Taken { mutable, ..taken.clone() })
        })
        .collect()
}

impl Checker {
    /// `lambda params: value`, where `wanted` says what it takes and gives.
    pub fn lambda(
        &mut self,
        lambda: &tree::Lambda,
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        if super::inner::special(&lambda.params) {
            return self.callback_defaults(lambda, wanted, span);
        }
        if lambda.params.is_empty() && wanted.is_none() {
            return self.closure(&[], &[], span, |checker| {
                let value = checker.last_value(&lambda.value);
                let gives = value.ty.clone();
                (Vec::new(), Some(value), gives)
            });
        }

        let Some(Type::Function(wanted)) = wanted else {
            let message = "nothing says what this `lambda` takes".to_owned();
            self.wrong_type(
                span,
                message,
                "make it a function",
                "def f(x: int) -> int:".to_owned(),
            );
            return self.broken();
        };

        if wanted.takes.len() != lambda.params.len() {
            let ty = Type::Function(wanted.clone());
            let count = lambda.params.len();
            let message = format!("here {ty} is needed, and this takes {count}");
            self.wrong(Kind::Type, span, message);
            return self.broken();
        }

        let params = lambda_params(lambda, wanted);

        self.lambda_closure(&params, &wanted.raises, span, |checker| {
            // What it gives may tell what an open type is.
            let is_open = wanted
                .gives
                .has(&|ty| matches!(ty, Type::Param(one) if !checker.open.contains_key(&one.name)));
            let value = match is_open || wanted.gives == Type::None {
                true => checker.last_value(&lambda.value),

                false => checker.expected(&lambda.value, &wanted.gives, |given| {
                    format!("this gives {given}, and {} is needed", wanted.gives)
                }),
            };

            let gives = value.ty.clone();
            (Vec::new(), Some(value), gives)
        })
    }

    /// Preserve the spelling of lambda parameter declarations in diagnostics.
    pub(super) fn lambda_closure(
        &mut self,
        params: &[(tree::Name, Taken)],
        raises: &[String],
        span: Span,
        body: impl FnOnce(&mut Self) -> (Vec<Stmt>, Option<Expr>, Type),
    ) -> (ExprKind, Type) {
        let result = self.closure(params, raises, span, body);
        if let ExprKind::Closure(one) = &result.0 {
            for &id in &one.params {
                self.vars[id].lambda = true;
            }
        }
        result
    }

    /// A function with these parameters. `body` reads its lines and the value behind them, and says what it
    /// gives.
    pub fn closure(
        &mut self,
        params: &[(tree::Name, Taken)],
        raises: &[String],
        span: Span,
        body: impl FnOnce(&mut Self) -> (Vec<Stmt>, Option<Expr>, Type),
    ) -> (ExprKind, Type) {
        let first = self.vars.len();
        let before = self.state.clone();
        let around = self.leave_around(span);
        let site = self.callback_site.replace(span.start);
        self.raises = raises.to_vec();

        let (vars, (lines, value, gives)) = self.nested(|checker| {
            let vars = params.iter().map(|(name, taken)| checker.param_in(name, taken));
            let vars: Vec<VarId> = vars.collect();
            let mut locals = checker.rebound_params(params, &vars);
            let (lines, mut value, gives) = body(checker);
            locals.extend(lines);
            locals.extend(checker.last_call(&mut value));
            (vars, (locals, value, gives))
        });

        self.come_back(around);
        self.callback_site = site;

        // The objects around it that it may look at or give.
        let mut looks: BTreeSet<VarId> = BTreeSet::new();
        let mut see = |one: &Expr| looks.extend(one.vars().into_iter().filter(|var| *var < first));
        every_value(&lines, &mut see);
        value.iter().for_each(&mut see);

        self.state = before;
        looks.iter().for_each(|var| self.vars[*var].is_lent = true);

        let ty = Type::Function(Box::new(Signature {
            takes: params.iter().map(|(_, taken)| taken.clone()).collect(),
            gives: gives.clone(),
            raises: raises.to_vec(),
            failure: self.callback_failure(raises, span),
        }));

        let looks = looks.into_iter().map(|var| self.local(var, span)).collect();
        let opens = params.iter().map(|(_, taken)| taken.is_open).collect();

        let made = Closure {
            yields: false,
            params: vars,
            opens,
            looks,
            forwarded: None,
            body: lines,
            value,
            gives,
            raises: raises.to_vec(),
        };
        (ExprKind::Closure(Box::new(made)), ty)
    }

    /// Local bindings for parameters reassigned on a branch inside this function.
    fn rebound_params(&mut self, params: &[(tree::Name, Taken)], vars: &[VarId]) -> Vec<Stmt> {
        let mut locals = Vec::new();
        for ((name, _), &var) in params.iter().zip(vars) {
            if self.apart.contains(&name.span.start) {
                let kind = self.own_copy(name, var);
                locals.push(Stmt { kind, span: name.span });
            }
        }
        locals
    }

    /// The variable for a parameter of such a function.
    fn param_in(&mut self, name: &tree::Name, taken: &Taken) -> VarId {
        let mode = if taken.mutable {
            self.mutable_input(&taken.ty, name.span);
            Mode::Mutable
        } else if taken.is_own {
            Mode::Take
        } else {
            Mode::Read
        };
        let var = self.variable(&name.text, taken.ty.clone(), Role::Param(mode), name.span);
        self.name_var(name, var);
        var
    }

    /// Takes away what goes on around a function in another one, since nothing of that goes on in there.
    fn leave_around(&mut self, span: Span) -> Around {
        Around {
            first_line: self.first_line.take(),
            tries: std::mem::take(&mut self.tries),
            loops: std::mem::take(&mut self.loops),
            caught: std::mem::take(&mut self.caught),
            rescues: std::mem::take(&mut self.rescues),
            raises: std::mem::take(&mut self.raises),
            at: std::mem::replace(&mut self.at, (None, format!("def at {}", span.start))),
            sealed: self.sealed.replace(self.vars.len()),
            depth: std::mem::replace(&mut self.depth, 0),
        }
    }

    /// Goes on with what was taken away.
    fn come_back(&mut self, around: Around) {
        (self.tries, self.loops) = (around.tries, around.loops);
        (self.caught, self.rescues) = (around.caught, around.rescues);
        self.raises = around.raises;
        self.absent_around(around.at);
        (self.sealed, self.depth) = (around.sealed, around.depth);
        self.first_line = around.first_line;
    }
}

/// Calls `see` with every value in these lines and in the blocks below them.
fn every_value(lines: &[Stmt], see: &mut impl FnMut(&Expr)) {
    for line in lines {
        line.values().into_iter().for_each(&mut *see);
        line.blocks().into_iter().for_each(|block| every_value(block, see));
    }
}
