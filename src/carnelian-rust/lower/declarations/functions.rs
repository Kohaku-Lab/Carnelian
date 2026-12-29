//! Functions and methods.

use crate::lower::declarations::Lowerer;
use crate::lower::errors::{full_name, is_special};
use crate::lower::forms::{Function, Param};
use crate::lower::names::{method_name, name};
use crate::lower::plan::Plan;
use crate::lower::types::{owned, param};
use crate::lower::values::Rep;
use crate::program::{self, is_public, Mode, Role, Variable};
use crate::types::Type;

impl Lowerer<'_> {
    /// A function with its body. A method belongs to `class`.
    pub fn function(&mut self, function: &program::Function, class: Option<&str>) -> Function {
        self.enters_function(function, class);

        let gives = match (&function.gives, &self.raises) {
            (Type::None, None) => None,
            (ty, None) => Some(owned(ty)),
            (ty, Some(error)) => Some(format!("Result<{}, {error}>", owned(ty))),
        };
        self.result.clone_from(&gives);
        let is_test = function.name.starts_with("test_")
            && class.is_none()
            && function.params.is_empty()
            && function.gives == Type::None;

        let params = function
            .params
            .iter()
            .map(|one| Param { name: name(&one.name), ty: param(&one.ty, one.mode) });

        Function {
            public: is_public(&function.name) || is_special(&function.name),
            generics: self.generics(&function.generics),
            is_spare: function.is_spare && !is_public(&function.name),
            name: if class.is_some() { method_name(&function.name) } else { name(&function.name) },
            doc: function.doc.clone(),
            receiver: function.receiver.map(|mode| match mode {
                Mode::Mutable => "&mut self",
                Mode::Read | Mode::Take => "&self",
            }),
            params: params.collect(),

            gives,
            raises: self.raises.is_some(),
            is_replaced: function.body.iter().any(replaces),
            is_test,
            body: self.body(&function.body),
            span: function.span,
        }
    }

    /// Notes what is known about a function before its first line.
    fn enters_function(&mut self, function: &program::Function, class: Option<&str>) {
        self.plan = Plan::new(function);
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
        (Role::Me(Mode::Mutable) | Role::Param(Mode::Mutable), _) => Rep::MutRef,
        (Role::Param(Mode::Read), Type::Maybe(_)) => Rep::Inside,
        (Role::Param(Mode::Read), ty) if ty.is_slice() => Rep::Slice,
        (Role::Me(_) | Role::Param(Mode::Read) | Role::Item, _) => Rep::Ref,
        (Role::Param(Mode::Take) | Role::Local, _) => Rep::Place,
        (Role::Waiting, _) => Rep::New,
    }
}

/// Whether a `try` in this line gives another value to a variable from before it.
fn replaces(line: &program::Stmt) -> bool {
    /// Whether it, or a line below it, gives such a value.
    fn gives(line: &program::Stmt) -> bool {
        matches!(line.kind, program::StmtKind::Set { is_first: false, .. })
            || line.blocks().into_iter().flatten().any(gives)
    }

    let is_try = matches!(line.kind, program::StmtKind::Try(_));
    is_try && gives(line) || line.blocks().into_iter().flatten().any(replaces)
}
