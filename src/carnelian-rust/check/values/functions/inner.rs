//! `def` in a function.

use crate::check::checker::Checker;
use crate::check::values::functions::names::given_in;
use crate::diagnostics::Kind;
use crate::program::{Expr, Role, StmtKind};
use crate::syntax::tree::{self, TypeForm};
use crate::types::{Taken, Type};

impl Checker {
    /// A function that only the lines around it know. It becomes a variable.
    pub fn inner_function(&mut self, one: &tree::Function) -> Vec<StmtKind> {
        let span = one.name.span;
        self.is_simple(one);

        let params = one.params.iter().map(|param| {
            let ty = match param.ty.form {
                TypeForm::LeftOut => self.told.get(&param.name.span.start).cloned(),
                _ => Some(self.type_of(&param.ty)),
            };
            let ty = ty.unwrap_or(Type::Broken);
            let is_open = false;
            (param.name.clone(), Taken { ty, is_open, is_own: false })
        });
        let params: Vec<(tree::Name, Taken)> = params.collect();

        // Without `->` it gives what its first `return` gives.
        let said = one.gives.as_ref().map(|written| self.type_of(written));
        let given = given_in(&one.body);
        let names = self.names.clone();
        given.iter().for_each(|name| drop(self.names.remove(name)));

        let gives = std::mem::take(&mut self.gives);
        self.inside.push(one.name.text.clone());
        let (kind, ty) = self.closure(&params, None, span, |checker| {
            checker.gives = said.clone().unwrap_or_else(|| checker.first_given(&one.body));
            let lines = checker.block(&one.body);
            checker.gives_something(one, &lines);
            (lines, None, checker.gives.clone())
        });
        self.inside.pop();
        self.gives = gives;
        self.names = names;

        let value = Expr { kind, ty: ty.clone(), span };
        let var = self.variable(&one.name.text, ty, Role::Local, span);
        self.looks_on(var, &value);
        self.land(var, &value);
        self.name_var(&one.name, var);
        if one.params.iter().any(|param| matches!(param.ty.form, TypeForm::LeftOut)) {
            let params = one.params.iter().map(|param| param.name.clone());
            self.left_out.insert(var, params.collect());
        }
        vec![StmtKind::Set { var, value, is_first: true }]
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
        if !one.raises.is_empty() {
            wrong("raises nothing");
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
        let names = var.and_then(|var| self.left_out.get(&var)).into_iter().flatten();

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
        let left_out: Vec<tree::Name> = self.left_out.values().flatten().cloned().collect();
        for name in left_out {
            let is_said = self.vars.iter().any(|var| {
                var.site == name.span.start && var.name == name.text && var.ty != Type::Broken
            });
            if !is_said {
                let message = format!("nothing says what `{}` is", name.text);
                self.wrong_type(name.span, message, "say it", format!("{}: int", name.text));
            }
        }
    }

    /// What the first `return` with a value gives, or nothing.
    fn first_given(&mut self, lines: &[tree::Stmt]) -> Type {
        let Some(value) = returned(lines) else {
            return Type::None;
        };

        // The names before that line are not known yet, so only a reading of all lines can tell.
        let (found, vars) = (self.found.len(), self.vars.len());
        let (state, names) = (self.state.clone(), self.names.clone());
        self.gives = Type::Broken;
        self.guessed = Some((value.span, Type::Broken));
        self.block(lines);
        let ty = self.guessed.take().map_or(Type::Broken, |(_, ty)| ty);

        self.found.truncate(found);
        self.vars.truncate(vars);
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
