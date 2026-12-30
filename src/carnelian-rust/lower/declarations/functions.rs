//! Functions and methods.

use crate::lower::declarations::Lowerer;
use crate::lower::errors::{full_name, is_special};
use crate::lower::forms::{Function, Helper, Param};
use crate::lower::names::{has_upper, is_lower_type, method_name, name, path, type_name};
use crate::lower::plan::Plan;
use crate::lower::types::{handed_over, lent, owned, param, viewed};
use crate::lower::values::Rep;
use crate::program::{self, is_public, Lent, Mode, Role, VarId, Variable};
use crate::types::{short, Type};

/// The anonymous lifetime arguments required by Rust in an async signature.
fn explicit_lifetimes(mut ty: Type) -> Type {
    if let Type::Rust(of) = &mut ty {
        let lifetime = || {
            Type::Param(Box::new(crate::types::TypeParam {
                name: "'_".to_owned(),
                ..Default::default()
            }))
        };
        of.args.splice(0..0, std::iter::repeat_with(lifetime).take(of.lifetimes));
    }
    ty
}

/// What stands before the body of a function.
struct Head {
    receiver: Option<&'static str>,
    generics: String,
    params: Vec<Param>,
    gives: Option<String>,
}

impl Head {
    /// Names the lifetime of what a result looks at, where Rust does not see it from the rest.
    fn says_what_lives(&mut self, lent: &Lent) {
        let borrows = self.params.iter().enumerate().filter(|(_, one)| one.ty.contains('&'));
        let borrows: Vec<usize> = borrows.map(|(at, _)| at).collect();

        let is_clear = match self.receiver {
            Some(_) => lent.params.is_empty(),
            None => borrows == lent.params && borrows.len() == 1,
        };
        if is_clear {
            return;
        }

        let named = |ty: &str| ty.replacen('&', "&'a ", 1);
        self.receiver = self.receiver.map(|own| if lent.me { "&'a self" } else { own });
        lent.params.iter().for_each(|at| self.params[*at].ty = named(&self.params[*at].ty));
        self.gives = self.gives.as_deref().map(named);

        self.generics = match self.generics.strip_prefix('<') {
            Some(others) => format!("<'a, {others}"),
            None => "<'a>".to_owned(),
        };
    }
}

impl Lowerer<'_> {
    /// A function with its body. A method belongs to `class`.
    pub fn function(&mut self, function: &program::Function, class: Option<&str>) -> Function {
        if function.is_async && class.is_none() && function.name == "main" {
            self.needs(Helper::BlockOn);
        }

        self.enters_function(function, class);
        let Head { receiver, generics, params, gives } = self.head(function, class);
        self.result.clone_from(&gives);

        let fn_name =
            if class.is_some() { method_name(&function.name) } else { name(&function.name) };
        let non_snake = has_upper(&fn_name)
            || params.iter().any(|p| has_upper(&p.name))
            || (0..function.vars.len()).any(|at| {
                !matches!(function.vars[at].role, Role::Me(_) | Role::Waiting)
                    && has_upper(&self.plan.rust(at))
            });
        let lower_type = function.generics.iter().any(|g| is_lower_type(&type_name(&g.name)));

        Function {
            is_async: function.is_async,
            decorators: function.decorators.iter().map(|mark| path(mark, name)).collect(),
            public: is_public(&function.name) || is_special(&function.name),
            generics,
            is_spare: function.is_spare && !is_public(&function.name),
            name: fn_name,
            written: match class {
                Some(owner) => format!("{}.{}", short(owner), function.name),
                None => function.name.clone(),
            },
            doc: function.doc.clone(),

            receiver,
            params,
            apart: function.copied_types.iter().map(|ty| type_name(ty)).collect(),

            gives,
            raises: self.raises.is_some(),
            is_replaced: function.body.iter().any(|line| replaces(line, &self.plan)),
            is_test: function.is_test,
            has_upper: non_snake,
            has_lower_type: lower_type,
            body: self.body(function),
            span: function.span,
        }
    }

    /// What stands before the body of a function.
    fn head(&mut self, function: &program::Function, class: Option<&str>) -> Head {
        let lent_of = function.lent.as_ref().filter(|_| !program::by_steps());
        let ty = match lent_of {
            Some(one) => lent(&function.gives, one.is_list),
            None => match &function.gives_own {
                Some(own) if program::by_steps() => handed_over(own),
                _ => owned(&function.gives),
            },
        };

        let gives = match (&function.gives, &self.raises) {
            (Type::None, None) => None,
            (_, None) => Some(ty),
            (_, Some(error)) => Some(format!("Result<{ty}, {error}>")),
        };

        let external = function.contract.as_deref().is_some_and(|path| path.starts_with("::"));
        let borrowed = function.vars.first().is_some_and(|var| var.is_view);
        let mut made = Head {
            receiver: function.receiver.map(|mode| match mode {
                Mode::Mutable if borrowed || external || !program::by_steps() => "&mut self",
                _ => "&self",
            }),
            generics: self.function_generics(function, class),
            params: self.params(function, class),
            gives,
        };

        if let Some(one) = lent_of {
            made.says_what_lives(one);
        }
        made
    }

    /// What a function takes.
    fn params(&self, function: &program::Function, class: Option<&str>) -> Vec<Param> {
        let is_free = class.is_none_or(|class| !self.has_traits.contains(class));

        // One that is given another value has a second variable behind it.
        let is_param = |var: &usize| matches!(function.vars[*var].role, Role::Param(_));
        let vars: Vec<VarId> = (0..function.vars.len()).filter(is_param).collect();

        // A trait needs one type for all functions, and so does one that is passed on.
        let params = function.params.iter().enumerate().map(|(at, one)| {
            let ty = if function.is_async && one.ty.foreign_in(|of| of.lifetimes > 0).is_some() {
                param(&one.ty.mapped(&mut explicit_lifetimes), one.mode)
            } else if one.is_view && program::by_steps() {
                viewed(&one.ty, one.mode)
            } else {
                param(&one.ty, one.mode)
            };

            // A function without a body has no variables.
            let Some(&var) = vars.get(at) else {
                return Param { mutable: false, name: self.local_name(&one.name), ty };
            };

            let ty = match ty.strip_prefix("&dyn Fn(") {
                Some(rest) if is_free && self.plan.told.is_only_called(var) => {
                    format!("impl Fn({rest}")
                }
                _ => ty,
            };

            let raw = self.plan.rust(var);
            let unused =
                !function.body.is_empty() && !self.plan.has_rust() && !self.plan.is_used(var);
            let param_name = if unused && !raw.starts_with('_') {
                format!("_{}", raw.trim_start_matches("r#"))
            } else {
                raw
            };

            let mutable =
                one.mode == Mode::Take && self.plan.changes(var) && !function.body.is_empty();
            Param { mutable, name: param_name, ty }
        });
        params.collect()
    }

    /// Notes what is known about a function before its first line.
    pub fn enters_function(&mut self, function: &program::Function, class: Option<&str>) {
        self.plan = Plan::new(function, &self.consts);
        let vars = function.vars.iter().enumerate();
        let reps = vars.map(|(var, one)| match one.role {
            // One with a line of its own stays there until its last use.
            Role::Waiting if self.plan.has_line(var) && !one.ty.is_plain() => Rep::Place,
            _ => rep(one),
        });
        self.reps = reps.collect();
        self.types = function.vars.iter().map(|var| var.ty.clone()).collect();

        self.raises = self.raised_type(&full_name(&function.name, class), &function.raises);
        self.raises_several = function.raises.len() > 1;
        self.lends = function.lent.as_ref().map(|one| one.is_list);
        self.derefs.clear();
        for (var, one) in function.vars.iter().enumerate() {
            if matches!(one.role, Role::Me(_)) && one.ty.is_plain() {
                self.derefs.insert(var);
            }
        }
        self.count_of_loops = 0;
    }
}

/// How a variable is held.
fn rep(var: &Variable) -> Rep {
    if var.ty.is_plain() {
        return Rep::Plain;
    }

    match (&var.role, &var.ty) {
        (Role::Param(Mode::Mutable), Type::Any(..)) => Rep::Slice,
        (Role::Me(Mode::Mutable) | Role::Param(Mode::Mutable), _) => Rep::MutRef,
        (Role::Param(Mode::Read), Type::Maybe(_)) => Rep::Inside,
        (Role::Param(Mode::Read), ty) if ty.is_slice() => Rep::Slice,
        (Role::Me(_) | Role::Param(Mode::Read) | Role::Item, _) => Rep::Ref,
        (Role::Param(Mode::Take) | Role::Local, _) => Rep::Place,
        (Role::Waiting, _) => Rep::New,
    }
}

/// A reassignment inside a `try`, or an update that is the variable's last use.
fn replaces(line: &program::Stmt, plan: &Plan) -> bool {
    /// Whether it, or a line below it, gives such a value.
    fn gives(line: &program::Stmt) -> bool {
        matches!(line.kind, program::StmtKind::Set { is_first: false, .. })
            || line.blocks().into_iter().flatten().any(gives)
    }

    match &line.kind {
        program::StmtKind::Try(_) => gives(line),
        program::StmtKind::Set { var, value, is_first: false } => {
            let mut last = false;
            value.walk(&mut |part| {
                if matches!(part.kind, program::ExprKind::Local(read) if read == *var) {
                    last |= plan.is_last(part);
                }
            });
            last
        }

        _ => line.blocks().into_iter().flatten().any(|line| replaces(line, plan)),
    }
}
