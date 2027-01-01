//! The parameters visible at calls of a locally declared function.

use crate::check::checker::{Checker, Head};
use crate::check::declarations::Choice;
use crate::diagnostics::Kind;
use crate::program::{Default, Expr, ExprKind, Mode, Param, Passing, Role, StmtKind, VarId};
use crate::syntax::{tree, write_value};
use crate::types::{Signature, Taken, Type};

/// The fixed signature of a closure after optional and extra arguments have been bound.
pub(super) fn taken(written: &[tree::Param], params: &[Param]) -> Vec<(tree::Name, Taken)> {
    written
        .iter()
        .zip(params)
        .map(|(p, param)| {
            let mutable = param.mode == Mode::Mutable;
            let taken = Taken { ty: param.ty.clone(), mutable, is_open: false, is_own: false };
            (p.name.clone(), taken)
        })
        .collect()
}

/// A fixed callback still takes positional arguments when they come from a tuple.
fn positional(signature: &Signature) -> Vec<Param> {
    signature
        .takes
        .iter()
        .enumerate()
        .map(|(i, taken)| {
            let mode = if taken.mutable { Mode::Mutable } else { Mode::Read };
            let mut p = Param::new(&format!("argument {}", i + 1), taken.ty.clone(), mode);
            p.is_open = taken.is_open;
            p
        })
        .collect()
}

/// Whether the declaration needs argument binding before the closure call.
pub(in crate::check::values::functions) fn special(written: &[tree::Param]) -> bool {
    written.iter().any(|p| p.default.is_some() || p.passing != Passing::Either)
}

impl Checker {
    /// A simple assignment, including any defaults bound to the surrounding scope.
    pub fn assigned_line(
        &mut self,
        name: &tree::Name,
        ty: Option<&tree::TypeName>,
        value: &tree::Expr,
    ) -> Vec<StmtKind> {
        if let tree::ExprKind::Lambda(one) = &value.kind {
            if ty.is_none() && special(&one.params) && !self.discarded_name(&name.text) {
                self.is_not_const(name);
                if self.names.contains_key(&name.text) {
                    let why = format!(
                        "`{}` cannot acquire a different local parameter list yet",
                        name.text
                    );

                    self.wrong_type(
                        name.span,
                        why,
                        "use another name",
                        "other = lambda ...".into(),
                    );
                    return vec![];
                }
                return self.declared_lambda(name, one, value.span);
            }
        }
        vec![self.assign(name, ty, value)]
    }

    /// A lambda with a parameter list known by its local name.
    fn declared_lambda(
        &mut self,
        name: &tree::Name,
        one: &tree::Lambda,
        span: crate::source::Span,
    ) -> Vec<StmtKind> {
        let (declared, mut lines) = self.local_parameters(&one.params);
        let params = taken(&one.params, &declared);
        let ready = params.iter().all(|(_, taken)| taken.ty != Type::Broken);
        let (kind, ty) = self.lambda_closure(&params, &[], span, |checker| {
            if !ready {
                return (vec![], None, Type::Broken);
            }
            let body = checker.value(&one.value);
            let gives = body.ty.clone();
            (vec![], Some(body), gives)
        });

        let expr = Expr { kind, ty: ty.clone(), span };
        let line = self.let_name(name, self.names.get(&name.text).cloned(), ty, expr);
        if let StmtKind::Set { var, .. } = &line {
            let names = one.params.iter().map(|p| p.name.clone()).collect();
            self.left_out.insert(*var, (names, Some(span)));
            self.register_params(*var, declared);
        }
        lines.push(line);
        lines
    }

    /// Parameters and any outer values to keep from the moment of the definition.
    pub(super) fn local_parameters(
        &mut self,
        written: &[tree::Param],
    ) -> (Vec<Param>, Vec<StmtKind>) {
        self.parameter_order(written, "parameters", false);
        let mut before = Vec::new();
        let params = written
            .iter()
            .map(|p| {
                let name = &p.name;
                let inferred = matches!(p.ty.form, tree::TypeForm::LeftOut);
                let mut ty = if inferred {
                    self.told.get(&name.span.start).cloned().unwrap_or(Type::Broken)
                } else {
                    let item = self.type_of(&p.ty);
                    match p.passing {
                        Passing::Args => Type::List(Box::new(item)),
                        Passing::Options => Type::Dict(Box::new(Type::Str), Box::new(item)),
                        _ => item,
                    }
                };

                let default = p.default.as_ref().map(|v| {
                    let value = if ty == Type::Broken {
                        let found = self.value(v);
                        ty = found.ty.clone();
                        found
                    } else {
                        self.expected(v, &ty, |given| {
                            format!("`{}` is {ty}, and this is {given}", name.text)
                        })
                    };
                    let value = self.keep_default(value, &mut before);
                    Default { value, written: write_value(v) }
                });

                if p.mode == Mode::Mutable && p.default.is_some() {
                    self.mutable(p, &ty);
                }
                let mut param = Param::new(&name.text, ty, p.mode);
                param.default = default;
                param.span = Some(name.span);
                param.passing = p.passing;
                param
            })
            .collect();
        (params, before)
    }

    /// An outer local in a default is read once; an independent expression runs per omission.
    fn keep_default(&mut self, value: Expr, before: &mut Vec<StmtKind>) -> Expr {
        if value.vars().is_empty() {
            return value;
        }
        let span = value.span;
        let var = self.variable("default", value.ty.clone(), Role::Local, span);
        self.holds_on(var, &value);
        before.push(StmtKind::Set { var, value, is_first: true });
        self.local(var, span)
    }

    /// Record only the declarations that have additional calling conventions.
    pub(super) fn register_params(&mut self, var: VarId, params: Vec<Param>) {
        if params.iter().any(|p| p.default.is_some() || p.passing != Passing::Either) {
            self.local_params.insert(var, params);
        }
    }

    /// A locally named function takes the same arguments as one in the module.
    pub(in crate::check::values::functions) fn bound_local(
        &mut self,
        of: &Expr,
        signature: &Signature,
        name: &str,
        args: &[tree::Arg],
        call: &tree::Expr,
    ) -> Option<(ExprKind, Type)> {
        let params = match of.root().and_then(|var| self.local_params.get(&var)) {
            Some(params) => params.clone(),
            None if args.iter().any(|arg| {
                matches!(arg.value.kind, tree::ExprKind::Unpacked { dict: false, .. })
            }) =>
            {
                if self.has_keyword(name, args) {
                    return Some(self.broken());
                }
                positional(signature)
            }
            None => return None,
        };

        let written = params.iter().map(|p| p.name.clone()).collect();
        let head = Head {
            params,
            written,
            gives: signature.gives.clone(),
            raises: signature.raises.clone(),
            ..Head::default()
        };
        let key = (None, name.to_owned());
        let given = self.arguments(&key, &head, Choice::default(), args, call.span);

        if let tree::ExprKind::Call { callee, .. } = &call.kind {
            let takes: Vec<Type> = given.args.iter().map(|arg| arg.ty.clone()).collect();
            self.tell(callee, &takes);
        }

        if let Some(head) = self.async_local(of) {
            if let Some(mut kind) = self.local_call(of, &given.args) {
                self.local_handoff(of, &mut kind, given.args.len(), call.span);
                return Some(self.called(kind, &head, given.waiting, call));
            }
            self.wrong(
                Kind::Type,
                call.span,
                "this form of a local async call is not supported yet",
            );
        }
        let (kind, _) = self.called_value(of.clone(), given.args, signature.gives.clone());
        Some(self.called(kind, &head, given.waiting, call))
    }
}
