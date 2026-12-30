//! A new function that looks at the names around it.

use std::collections::BTreeSet;

use crate::check::checker::Checker;
use crate::check::failing::{Catching, Caught};
use crate::check::flow::Loop;
use crate::check::sharing::Site;
use crate::check::values::Frame;
use crate::diagnostics::Kind;
use crate::program::{Closure, Expr, ExprKind, Mode, Role, Stmt, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::{Signature, Taken, Type};

/// The `part` of a site for what a function that is a value looks at.
const SEEN: usize = 16;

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
}

impl Checker {
    /// `lambda params: value`, where `wanted` says what it takes and gives.
    pub fn lambda(
        &mut self,
        lambda: &tree::Lambda,
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        if lambda.params.is_empty() && wanted.is_none() {
            return self.closure(&[], None, span, |checker| {
                let value = checker.value(&lambda.value);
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

        let params: Vec<(tree::Name, Taken)> =
            lambda.params.iter().cloned().zip(wanted.takes.iter().cloned()).collect();
        self.closure(&params, wanted.raises.as_ref(), span, |checker| {
            // What it gives may tell what an open type is.
            let is_open = wanted
                .gives
                .has(&|ty| matches!(ty, Type::Param(one) if !checker.open.contains_key(&one.name)));
            let value = match is_open || wanted.gives == Type::None {
                true => checker.value(&lambda.value),

                false => checker.expected(&lambda.value, &wanted.gives, |given| {
                    format!("this gives {given}, and {} is needed", wanted.gives)
                }),
            };

            let gives = value.ty.clone();
            (Vec::new(), Some(value), gives)
        })
    }

    /// A function with these parameters. `body` reads its lines and the value behind them, and says what it
    /// gives.
    pub fn closure(
        &mut self,
        params: &[(tree::Name, Taken)],
        raises: Option<&String>,
        span: Span,
        body: impl FnOnce(&mut Self) -> (Vec<Stmt>, Option<Expr>, Type),
    ) -> (ExprKind, Type) {
        let first = self.vars.len();
        let before = self.state.clone();
        let around = self.leave_around(span);
        self.raises = raises.into_iter().cloned().collect();

        let (vars, (lines, value, gives)) = self.nested(|checker| {
            let vars = params.iter().map(|(name, taken)| checker.param_in(name, taken));
            let vars: Vec<VarId> = vars.collect();
            let mut locals = checker.rebound_params(params, &vars);
            let (lines, value, gives) = body(checker);
            locals.extend(lines);
            if let Some(value) = value.as_ref().filter(|value| value.ty.can_change()) {
                checker.give_new(value, first);
            }
            (vars, (locals, value, gives))
        });

        self.come_back(around);

        // The objects around it that it may look at or give.
        let mut looks: BTreeSet<VarId> = BTreeSet::new();
        let mut see = |one: &Expr| looks.extend(one.vars().into_iter().filter(|var| *var < first));
        every_value(&lines, &mut see);
        value.iter().for_each(&mut see);

        self.state = before;
        self.state.heap.vars.resize(self.vars.len(), Default::default());
        self.looked_at(&looks, span);

        let takes = params.iter().map(|(_, taken)| taken.clone()).collect();
        let ty = Type::Function(Box::new(Signature {
            takes,
            gives: gives.clone(),
            raises: raises.cloned(),
        }));

        let looks = looks.into_iter().map(|var| self.local(var, span)).collect();
        let opens = params.iter().map(|(_, taken)| taken.is_open).collect();
        let made = Closure {
            params: vars,
            opens,
            looks,
            body: lines,
            value,
            gives,
            raises: raises.cloned(),
        };
        (ExprKind::Closure(Box::new(made)), ty)
    }

    /// Local bindings for parameters reassigned on a branch inside this function.
    fn rebound_params(&mut self, params: &[(tree::Name, Taken)], vars: &[VarId]) -> Vec<Stmt> {
        let mut locals = Vec::new();
        for ((name, _), &var) in params.iter().zip(vars) {
            if self.by_steps && self.apart.contains(&name.span.start) {
                let kind = self.own_copy(name, var);
                locals.push(Stmt { kind, span: name.span });
            }
        }
        locals
    }

    /// The variable for a parameter of such a function.
    fn param_in(&mut self, name: &tree::Name, taken: &Taken) -> VarId {
        let mode = if taken.is_own { Mode::Take } else { Mode::Read };
        let var = self.variable(&name.text, taken.ty.clone(), Role::Param(mode), name.span);
        self.given(var, mode);
        self.name_var(name, var);
        var
    }

    /// Notes which variables a function at `span` looks at.
    fn looked_at(&mut self, looks: &BTreeSet<VarId>, span: Span) {
        let heap = &mut self.state.heap;
        let seen = looks.iter().flat_map(|var| heap.vars[*var].iter().cloned()).collect();
        heap.results.insert(Site::new(span, SEEN), seen);

        for var in looks {
            self.vars[*var].is_lent = true;
            self.vars[*var].has_alias |= !self.by_steps;
        }
    }

    /// Takes away what goes on around a function in another one, since nothing of that goes on in there.
    fn leave_around(&mut self, span: Span) -> Around {
        Around {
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
        (self.raises, self.at) = (around.raises, around.at);
        (self.sealed, self.depth) = (around.sealed, around.depth);
    }

    /// The objects that a function which is a value looks at.
    pub fn seen_by(&self, value: &Expr) -> crate::check::sharing::Nodes {
        let site = Site::new(value.span, SEEN);
        self.state.heap.results.get(&site).cloned().unwrap_or_default()
    }
}

/// Calls `see` with every value in these lines and in the blocks below them.
fn every_value(lines: &[Stmt], see: &mut impl FnMut(&Expr)) {
    for line in lines {
        line.values().into_iter().for_each(&mut *see);
        line.blocks().into_iter().for_each(|block| every_value(block, see));
    }
}
