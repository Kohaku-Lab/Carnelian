//! Calls of a function that is a value, and functions that become one.

use crate::check::checker::{Checker, Head};
use crate::check::values::calls::many;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, ExprKind, Mode, Role, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::{short, Signature, Taken, Type};

impl Checker {
    /// `name(args)`, where the name means a function that is a value.
    pub fn call_value(
        &mut self,
        of: Expr,
        name: &str,
        args: &[tree::Arg],
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        let Type::Function(signature) = of.ty.clone() else {
            return self.not_called(args);
        };

        if self.has_keyword(name, args) {
            return self.not_called(args);
        }
        if args.len() != signature.takes.len() {
            let (wanted, given) = (many(signature.takes.len()), many(args.len()));
            let message = format!("`{name}` takes {wanted}, and gets {given}");
            self.wrong_type(call.span, message, "what it takes", format!("{name}: {}", of.ty));
            return self.not_called(args);
        }

        let args = args.iter().zip(&signature.takes).map(|(arg, taken)| {
            let value = self.expected(&arg.value, &taken.ty, |given| {
                format!("`{name}` takes {} here, and this is {given}", taken.ty)
            });
            opened(value, taken.is_open, false)
        });

        let args: Vec<Expr> = args.collect();
        if let tree::ExprKind::Call { callee, .. } = &call.kind {
            let takes: Vec<Type> = args.iter().map(|arg| arg.ty.clone()).collect();
            self.tell(callee, &takes);
        }
        self.called_value(of, args, signature.gives, call.span)
    }

    /// Calls a function in a field or a collection held by a field.
    pub fn call_field(
        &mut self,
        of: Expr,
        name: &tree::Name,
        ty: Type,

        how: crate::check::crates::Written,
    ) -> (ExprKind, Type) {
        self.is_of_this_file(&of.ty, name);
        let kind = ExprKind::Field { of: Box::new(of), name: name.text.clone() };
        let field = Expr { kind, ty, span: name.span };
        if how.brackets.is_none() {
            return self.call_value(field, &name.text, how.args, how.call);
        }

        let tree::ExprKind::Call { callee, .. } = &how.call.kind else { return self.broken() };
        let item = self.value(callee);
        if !matches!(item.ty, Type::Function(_)) {
            self.wrong(Kind::Type, callee.span, "only a function can be called");
            return self.not_called(how.args);
        }
        self.call_value(item, &name.text, how.args, how.call)
    }

    /// The call with its values.
    pub fn called_value(
        &mut self,
        of: Expr,
        args: Vec<Expr>,
        gives: Type,

        span: Span,
    ) -> (ExprKind, Type) {
        if gives.can_change() {
            self.gives_new(&gives, span);
        }
        (ExprKind::CallValue { of: Box::new(of), args }, gives)
    }

    /// A function of the program as a value, by its name.
    pub fn as_value(&mut self, name: &str, head: &Head, span: Span) -> (ExprKind, Type) {
        self.is_there_for(name, head, span);
        if head.is_async {
            let message = format!("`{name}` is async and cannot be used as a callback");
            self.wrong_type(span, message, "call it directly", format!("await {name}(...)"));
            return self.broken();
        }

        let changes = head.params.iter().any(|param| param.mode != Mode::Read);
        let special =
            head.params.iter().any(|param| param.passing != crate::program::Passing::Either);
        let what = match () {
            () if special => "requires starred or keyword arguments",
            () if changes => "changes or keeps what it is given",
            () if !head.raises.is_empty() => "may fail",
            () => "leaves a type open",
        };

        if special || changes || !head.raises.is_empty() || !head.generics.is_empty() {
            let message = format!("`{}` {what}, and such a function cannot", short(name));
            let write = format!("lambda x: {}(...)", short(name));
            self.wrong_type(span, message, "say what to do instead", write);
            return self.broken();
        }

        let takes = head.params.iter().map(|param| Taken {
            ty: param.ty.clone(),
            is_open: false,
            is_own: false,
        });

        let signature =
            Signature { takes: takes.collect(), gives: head.gives.clone(), raises: None };
        self.passed_by(&signature, span, |checker, args| {
            let key = (None, name.to_owned());
            let all: Vec<&Expr> = args.iter().collect();
            checker.call_effects(&key, &all, &head.gives, span);
            let (function, types) = (name.to_owned(), Vec::new());
            let lent = checker.lent_by(head).map(Box::new);
            let gives_own = head.gives_own.clone();

            ExprKind::Call {
                is_async: false,
                function,
                types,
                is_told: true,
                args,
                lent,
                gives_own,
            }
        })
    }

    /// The value as a function of type `wanted`, where another one lends small values too.
    pub fn as_function(&mut self, value: Expr, wanted: &Type) -> Expr {
        let (Type::Function(wanted), Type::Function(given)) = (wanted, value.ty.clone()) else {
            return value;
        };
        let is_open =
            |one: &Signature| one.takes.iter().map(|one| one.is_open).collect::<Vec<bool>>();
        let is_own = |one: &Signature| one.takes.iter().any(|one| one.is_own && !one.ty.is_plain());
        let is_same = is_open(wanted) == is_open(&given) && is_own(wanted) == is_own(&given);
        if wanted.takes.len() != given.takes.len() || is_same {
            return value;
        }

        // A new one takes things in the way that is wanted.
        if let ExprKind::Closure(mut one) = value.kind {
            one.opens = is_open(wanted);
            for (var, _) in one.params.iter().zip(&wanted.takes).filter(|(_, taken)| taken.is_own) {
                self.vars[*var].role = Role::Param(Mode::Take);
            }
            let takes = given.takes.into_iter().zip(&wanted.takes);
            let takes = takes.map(|(taken, wanted)| Taken { ty: taken.ty, ..wanted.clone() });
            let ty = Signature { takes: takes.collect(), gives: given.gives, raises: None };
            let ty = Type::Function(Box::new(ty));
            return Expr { kind: ExprKind::Closure(one), ty, span: value.span };
        }

        let span = value.span;
        let (kind, ty) = self.passed_by(wanted, span, |checker, args| {
            let args = args.into_iter().zip(&given.takes);
            let args = args.map(|(arg, taken)| opened(arg, taken.is_open, false)).collect();
            checker.called_value(value, args, given.gives.clone(), span).0
        });
        Expr { kind, ty, span }
    }

    /// A function that gives its parameters on to `call`.
    fn passed_by(
        &mut self,
        signature: &Signature,
        span: Span,
        call: impl FnOnce(&mut Self, Vec<Expr>) -> ExprKind,
    ) -> (ExprKind, Type) {
        let params = signature.takes.iter().enumerate().map(|(at, taken)| {
            let name = tree::Name { text: format!("arg{}", at + 1), span };
            (name, taken.clone())
        });
        let params: Vec<(tree::Name, Taken)> = params.collect();

        self.closure(&params, None, span, |checker| {
            let first: VarId = checker.vars.len() - params.len();
            let args = (first..checker.vars.len()).map(|var| checker.local(var, span)).collect();
            let kind = call(checker, args);
            let gives = signature.gives.clone();
            (Vec::new(), Some(Expr { kind, ty: gives.clone(), span }), gives)
        })
    }

    /// Notes that a variable has a function which looks at others. They stay as they are while it is used.
    pub fn looks_on(&mut self, var: VarId, value: &Expr) {
        if self.by_steps {
            return;
        }
        if let ExprKind::Closure(one) = &value.kind {
            self.vars[var].looks_into = one.looks.iter().filter_map(Expr::root).collect();
        }
    }

    /// Checks that no function that is still used looks at a variable, which changes at `span`.
    pub fn nobody_looks(&mut self, var: VarId, span: Span) {
        if self.by_steps {
            return;
        }

        if self.sealed.is_some_and(|first| var < first && var < self.vars.len()) {
            let name = &self.vars[var].name;
            let message =
                format!("a function in another one only looks at `{name}`, which is not its own");
            let write = format!("def f(mutable {name}: ...):");
            self.wrong_type(span, message, "put it beside this one, and say so", write);
            return;
        }

        let looks = |one: &VarId| {
            let one = &self.vars[*one];
            matches!(one.ty, Type::Function(_)) && one.looks_into.contains(&var)
        };
        let user = (0..self.vars.len()).filter(looks).find(|one| self.is_live(*one));

        if let Some(user) = user {
            let message =
                format!("`{}` looks at this, and would see the change", self.vars[user].name);
            let wrong = Diagnostic::new(Kind::Type, span, message);
            let wrong = wrong.or("give the new value a name of its own", "other = ...");
            self.found.push(wrong.or("change a copy", "own = clone(...)"));
        }
    }
}

/// The value where a type is open, so that even a small one is lent.
pub fn opened(value: Expr, is_open: bool, optional: bool) -> Expr {
    if !is_open || value.ty == Type::Broken {
        return value;
    }
    let (ty, span) = (value.ty.clone(), value.span);
    Expr { kind: ExprKind::Open { value: Box::new(value), optional }, ty, span }
}
