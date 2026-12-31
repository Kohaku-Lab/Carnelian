//! `def` in a function.

use crate::check::checker::Checker;
use crate::check::flow::Binding;
use crate::check::values::functions::names::given_in;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, StmtKind};
use crate::source::Span;
use crate::syntax::tree::{self, TypeForm};
use crate::types::{Taken, Type};

impl Checker {
    /// A function that only the lines around it know. It becomes a variable.
    pub fn inner_function(&mut self, one: &tree::Function) -> Vec<StmtKind> {
        let span = one.name.span;
        self.is_simple(one);
        self.local_definition(&one.name);

        let params = self.inner_parameters(one);

        let said = one.gives.as_ref().map(|written| self.type_of(written));
        let given = given_in(&one.body);
        let names = self.names.clone();
        given.iter().for_each(|name| drop(self.names.remove(name)));

        let gives = std::mem::take(&mut self.gives);
        self.inside.push(one.name.text.clone());
        let given = said.clone().unwrap_or(Type::Broken);
        let (result, raises) = self.factory_result(one, given, &[]);
        let pending = self.begin_local(one, &params, &result, &raises);
        let outer = self.yields.take();

        let (mut kind, ty) = self.closure(&params, &raises, span, |checker| {
            checker.prepare_producer(one, &result);
            if checker.yields.is_some() {
                return (checker.block(&one.body), None, result);
            }

            checker.gives = checker.local_result(one, said, pending);
            let lines = checker.block(&one.body);
            checker.gives_something(one, &lines);
            (lines, None, checker.gives.clone())
        });

        if let Some(missing) = self.callback_issues.get_mut(&span.start) {
            for issue in missing {
                issue.inner = Some(one.name.text.clone());
            }
        }

        self.inside.pop();
        if let ExprKind::Closure(inner) = &mut kind {
            inner.yields = self.yields.is_some();
        }
        self.yields = outer;
        self.gives = gives;
        self.names = names;

        let mut value = Expr { kind, ty, span };
        let var = self.end_local(one, pending, &mut value);
        self.hides(&one.name, (span.start, span.end), "def other_NAME(...):");
        self.name_var(&one.name, var);
        self.unknown_parameters(one, var);
        vec![StmtKind::Set { var, value, is_first: true }]
    }

    /// A nested definition can hide an enclosing function without replacing its binding.
    fn local_definition(&mut self, name: &tree::Name) {
        let bound = self.meaning(&name.text).and_then(|b| b.place.root());
        if !self.sealed.zip(bound).is_some_and(|(first, var)| var < first) {
            self.replacing_function(name);
        }
    }

    /// Only a use outside the definition can supply missing parameter types.
    fn unknown_parameters(&mut self, one: &tree::Function, var: crate::program::VarId) {
        if one.params.iter().any(|param| matches!(param.ty.form, TypeForm::LeftOut)) {
            let params = one.params.iter().map(|param| param.name.clone());
            self.left_out.insert(var, (params.collect(), None));
        }
    }

    /// Parameters as declared or inferred at the first call.
    fn inner_parameters(&mut self, one: &tree::Function) -> Vec<(tree::Name, Taken)> {
        let params = one.params.iter().map(|param| {
            let ty = match param.ty.form {
                TypeForm::LeftOut => self.told.get(&param.name.span.start).cloned(),
                _ => Some(self.type_of(&param.ty)),
            };
            let ty = ty.unwrap_or(Type::Broken);
            (param.name.clone(), Taken { ty, is_open: false, is_own: false })
        });
        params.collect()
    }

    /// `name = lambda ...: ...` without a known type; its parameters are learned from its first use.
    pub fn assigned_lambda(
        &mut self,
        name: &tree::Name,
        before: Option<Binding>,
        wanted: Option<&Type>,
        value: &tree::Expr,
    ) -> Option<StmtKind> {
        let tree::ExprKind::Lambda(one) = &value.kind else { return None };
        if wanted.is_some() || one.params.is_empty() {
            return None;
        }

        let params: Vec<(tree::Name, Taken)> = one
            .params
            .iter()
            .map(|param| {
                let ty = self.told.get(&param.span.start).cloned().unwrap_or(Type::Broken);
                (param.clone(), Taken { ty, is_open: false, is_own: false })
            })
            .collect();

        let ready = params.iter().all(|(_, taken)| taken.ty != Type::Broken);
        let (kind, ty) = self.closure(&params, &[], value.span, |checker| {
            if !ready {
                return (Vec::new(), None, Type::Broken);
            }
            let body = checker.value(&one.value);
            let gives = body.ty.clone();
            (Vec::new(), Some(body), gives)
        });

        let expr = Expr { kind, ty: ty.clone(), span: value.span };
        let line = self.let_name(name, before, ty, expr);
        if let StmtKind::Set { var, .. } = &line {
            self.left_out.insert(*var, (one.params.clone(), Some(value.span)));
        }
        Some(line)
    }

    /// Evaluates an untyped assignment value, rejecting bare `None` and void calls.
    pub fn assigned_untyped(&mut self, name: &str, value: &tree::Expr) -> Expr {
        let value = self.value(value);
        if matches!(value.kind, ExprKind::Nothing) {
            let message = format!("nothing says what `{name}` is when it is not None");
            let write = format!("{name}: int | None = None");
            self.wrong_type(value.span, message, "say its type", write);
            return self.broken_at(value.span);
        }

        if value.ty == Type::None {
            let message = format!("this gives nothing, and `{name}` needs a value");
            self.wrong(Kind::Type, value.span, message);
        }
        value
    }

    /// Checks that a function in another one asks for nothing that only one at the left edge can have.
    fn is_simple(&mut self, one: &tree::Function) {
        let span = one.name.span;
        let mut wrong = |what: &str| {
            let message = format!("a function in another one {what} so far");
            let write = format!("def _{}(...):", one.name.text);
            self.wrong_type(span, message, "put it beside this one", write);
        };

        if one.params.iter().any(|param| param.passing != tree::Passing::Either) {
            wrong("takes no starred or keyword-only parameters");
        }

        if !one.generics.is_empty() {
            wrong("leaves no type open");
        }
        if one.params.iter().any(|param| param.mode != tree::Mode::Read) {
            wrong("only looks at what it is given");
        }

        if one.params.iter().any(|param| param.default.is_some()) {
            wrong("has no defaults");
        }
        if let Some(receiver) = &one.receiver {
            self.wrong(Kind::Type, receiver.span, "only a method in a class has `self`");
        }
    }

    /// Whether a value is the name of a function in this one that leaves out a type which nobody knows yet.
    pub fn is_untold(&self, value: &tree::Expr) -> bool {
        self.untold(value).next().is_some()
    }

    /// The parameters without a type of such a function, each with its place among all of them.
    fn untold<'a>(&'a self, value: &tree::Expr) -> impl Iterator<Item = (usize, &'a tree::Name)> {
        let var = match &value.kind {
            tree::ExprKind::Name(name) => self.place_of(name, true).and_then(|one| one.root()),
            _ => None,
        };
        let function = var.map(|var| &self.vars[var].ty);
        let names = var
            .and_then(|var| self.left_out.get(&var))
            .map(|(names, _)| names.as_slice())
            .into_iter()
            .flatten();

        names.enumerate().filter(move |(at, name)| {
            let is_said = match function {
                Some(Type::Function(one)) => one.takes[*at].ty != Type::Broken,
                _ => true,
            };
            !is_said && !self.told.contains_key(&name.span.start)
        })
    }

    /// Notes what a function takes where it is used. Its lines are then read again.
    pub fn tell(&mut self, value: &tree::Expr, takes: &[Type]) {
        let total = match &value.kind {
            tree::ExprKind::Name(name) => self
                .place_of(name, true)
                .and_then(|one| one.root())
                .and_then(|var| self.left_out.get(&var))
                .map(|(names, _)| names.len()),
            _ => None,
        };
        if total != Some(takes.len()) {
            return;
        }

        let is_known = |ty: &Type| !ty.has(&|one| *one == Type::Broken) && *ty != Type::None;
        let told = self.untold(value).filter_map(|(at, name)| {
            let ty = takes.get(at).filter(|ty| is_known(ty))?;
            Some((name.span.start, ty.clone()))
        });

        let told: Vec<(usize, Type)> = told.collect();
        self.again |= !told.is_empty();
        self.told.extend(told);
    }

    /// Says which parameters have no type, when nothing in the whole function told it.
    pub fn all_are_told(&mut self) {
        let mut entries: Vec<(Vec<tree::Name>, Option<Span>)> =
            self.left_out.values().cloned().collect();
        entries.sort_by_key(|(names, span)| {
            span.map(|s| s.start).or_else(|| names.first().map(|n| n.span.start))
        });

        for (names, lambda) in entries {
            let is_missing = |name: &tree::Name| {
                !self.vars.iter().any(|var| {
                    var.site == name.span.start && var.name == name.text && var.ty != Type::Broken
                })
            };
            let missing: Vec<tree::Name> = names.into_iter().filter(is_missing).collect();
            if missing.is_empty() {
                continue;
            }

            if let Some(span) = lambda {
                let message = "nothing says what this `lambda` takes".to_owned();
                let write = "def f(x: int) -> int:".to_owned();
                self.wrong_type(span, message, "make it a function", write);
                continue;
            }

            for name in missing {
                let message = format!("nothing says what `{}` is", name.text);
                self.wrong_type(name.span, message, "say it", format!("{}: int", name.text));
            }
        }
    }

    /// What the first `return` with a value gives, or nothing.
    pub(super) fn first_given(&mut self, lines: &[tree::Stmt]) -> Type {
        let Some(value) = returned(lines) else {
            return Type::None;
        };

        // The names before that line are not known yet, so only a reading of all lines can tell.
        let (found, vars) = (self.found.len(), self.vars.len());
        let (state, names) = (self.state.clone(), self.names.clone());
        self.gives = Type::Broken;
        let outer = self.guessed.replace((value.span, Type::Broken));
        self.with_local_functions(|checker| checker.block(lines));
        let ty = std::mem::replace(&mut self.guessed, outer).map_or(Type::Broken, |(_, ty)| ty);

        self.found.truncate(found);
        self.forget_vars(vars);
        (self.state, self.names) = (state, names);
        ty
    }
}

/// The value of the first `return` that has one.
fn returned(lines: &[tree::Stmt]) -> Option<&tree::Expr> {
    lines.iter().find_map(|line| match &line.kind {
        tree::StmtKind::Return(Some(value)) => Some(value),
        _ => line.blocks().into_iter().find_map(returned),
    })
}
