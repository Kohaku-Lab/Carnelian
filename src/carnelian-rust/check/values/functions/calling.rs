//! Calls of a function that is a value, and functions that become one.

use super::opened;
use crate::check::checker::{Checker, Head};
use crate::check::crates::Written;
use crate::check::values::calls::many;
use crate::diagnostics::Kind;
use crate::program::{Exit, Expr, ExprKind, Mode, Passing, Rescue, Role, VarId};
use crate::source::Span;
use crate::syntax::{tree, write_value};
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
            if matches!(of.ty.bare(), Type::Function(_)) {
                let why = format!("`{name}` may be None");
                self.wrong_type(of.span, why, "check it first", format!("if {name} is not None:"));
            }
            return self.not_called(args);
        };

        if let Some(call) = self.bound_local(&of, &signature, name, args, call) {
            return call;
        }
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
            if !taken.mutable {
                return opened(value, taken.is_open, false);
            }
            let param = crate::program::Param::new(name, taken.ty.clone(), Mode::Mutable);
            self.passed(&(None, name.to_owned()), &param, value, &arg.value)
        });

        let args: Vec<Expr> = args.collect();
        if let tree::ExprKind::Call { callee, .. } = &call.kind {
            let takes: Vec<Type> = args.iter().map(|arg| arg.ty.clone()).collect();
            self.tell(callee, &takes);
        }

        if let Some(head) = self.async_local(&of) {
            if let Some(mut kind) = self.local_call(&of, &args) {
                self.local_handoff(&of, &mut kind, args.len(), call.span);
                return self.called(kind, &head, vec![], call);
            }
        }
        let (kind, ty) = self.called_value(of, args, signature.gives);
        if signature.raises.is_empty() {
            return (kind, ty);
        }
        let made = Expr { kind, ty, span: call.span };
        self.handled(made, &signature.raises, &write_value(call))
    }

    /// Calls a function in a field or a collection held by a field.
    pub fn call_field(
        &mut self,
        of: Expr,
        name: &tree::Name,
        ty: Type,

        how: Written,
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
    pub fn called_value(&mut self, of: Expr, args: Vec<Expr>, gives: Type) -> (ExprKind, Type) {
        if let Some(direct) = self.local_call(&of, &args) {
            return (direct, gives);
        }
        (ExprKind::CallValue { of: Box::new(of), args }, gives)
    }

    /// A function of the program as a value, by its name.
    pub fn as_value(&mut self, name: &str, head: &Head, span: Span) -> (ExprKind, Type) {
        self.is_there_for(name, head, span);
        if !self.can_be_value(name, head, span) {
            return self.broken();
        }

        let takes = head.params.iter().map(|param| Taken {
            ty: param.ty.clone(),
            mutable: param.mode == Mode::Mutable,
            is_open: false,
            is_own: false,
        });

        let signature = Signature {
            takes: takes.collect(),
            gives: head.gives.clone(),
            raises: head.raises.clone(),
            failure: self.callback_failure(&head.raises, span),
        };

        self.passed_by(&signature, span, |checker, args| {
            let (function, types) = (name.to_owned(), Vec::new());
            let lent = checker.lent_by(head).map(Box::new);
            let gives_own = head.gives_own.clone();

            let kind = ExprKind::Call {
                is_async: false,
                returned: Vec::new(),
                function,
                types,
                is_told: true,
                args,
                lent,
                gives_own,
            };
            forward(kind, &signature, span)
        })
    }

    /// Whether a function of the program can be a value. If not, says what to write instead.
    fn can_be_value(&mut self, name: &str, head: &Head, span: Span) -> bool {
        if head.is_async {
            let message = format!("`{name}` is async and cannot be used as a callback");
            self.wrong_type(span, message, "call it directly", format!("await {name}(...)"));
            return false;
        }

        let changes = head.params.iter().any(|param| param.mode == Mode::Take);
        let special = head.params.iter().any(|param| param.passing != Passing::Either);
        let what = match () {
            () if special => "requires starred or keyword arguments",
            () if changes => "changes or keeps what it is given",
            () => "leaves a type open",
        };

        if special || changes || !head.generics.is_empty() {
            let message = format!("`{}` {what}, and such a function cannot", short(name));
            let write = format!("lambda x: {}(...)", short(name));
            self.wrong_type(span, message, "say what to do instead", write);
            return false;
        }
        true
    }

    /// The errors of a function, each with the one that another type has for it, and those for which it has none.
    fn named_above(
        &self,
        given: &Signature,
        wanted: &Signature,
    ) -> (Vec<(String, String)>, Vec<String>) {
        let (mut by, mut others) = (Vec::new(), Vec::new());
        for error in &given.raises {
            match wanted.raises.iter().find(|one| self.covers(one, error)) {
                Some(above) => by.push((error.clone(), above.clone())),
                None => others.push(error.clone()),
            }
        }
        (by, others)
    }

    /// The value as a function of type `wanted`, where another one lends small values too.
    pub fn as_function(&mut self, value: Expr, wanted: &Type) -> Expr {
        let (Type::Function(wanted), Type::Function(given)) = (wanted, &value.ty) else {
            return value;
        };
        if !given.fits(wanted) || given == wanted {
            return value;
        }

        let (by, others) = self.named_above(given, wanted);
        by.iter().for_each(|(error, above)| self.error_by(error, above));

        if let Some(error) = others.first() {
            self.named_callback_error(&value, given, wanted);
            let message = format!(
                "this function may raise `{}`, which the expected function type does not allow",
                short(error)
            );
            self.wrong(Kind::Type, value.span, message);
            return self.broken_at(value.span);
        }

        let is_open =
            |one: &Signature| one.takes.iter().map(|one| one.is_open).collect::<Vec<bool>>();
        let is_own = |one: &Signature| one.takes.iter().any(|one| one.is_own && !one.ty.is_plain());
        if given.needs_adapter(wanted) {
            let given = given.clone();
            return self.forwarded(value, &given, wanted);
        }

        if wanted.failure == given.failure
            && is_own(wanted) == is_own(given)
            && is_open(wanted) == is_open(given)
        {
            return value;
        }

        let given = given.clone();
        if let ExprKind::Closure(mut one) = value.kind {
            one.opens = is_open(wanted);
            one.raises.clone_from(&wanted.raises);
            for (var, _) in one.params.iter().zip(&wanted.takes).filter(|(_, taken)| taken.is_own) {
                self.vars[*var].role = Role::Param(Mode::Take);
            }

            let ty = Type::Function(wanted.clone());
            return Expr { kind: ExprKind::Closure(one), ty, span: value.span };
        }

        self.forwarded(value, &given, wanted)
    }

    /// A function around another one, with the types that are wanted.
    fn forwarded(&mut self, value: Expr, given: &Signature, wanted: &Signature) -> Expr {
        let span = value.span;
        let var = self.variable("callback", value.ty.clone(), Role::Waiting, span);
        self.vars[var].adapter = given.needs_adapter(wanted);
        let (mut kind, _) = self.passed_by(wanted, span, |checker, args| {
            let args = args.into_iter().zip(&given.takes);
            let args = args.map(|(arg, taken)| opened(arg, taken.is_open, false)).collect();
            let callee = checker.local(var, span);
            let kind = checker.called_value(callee, args, given.gives.clone()).0;
            forward(kind, given, span)
        });

        if let ExprKind::Closure(one) = &mut kind {
            one.looks = vec![value];
            one.forwarded = Some(var);
        }
        Expr { kind, ty: Type::Function(Box::new(wanted.clone())), span }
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

        self.closure(&params, &signature.raises, span, |checker| {
            let first: VarId = checker.vars.len() - params.len();
            let args = (first..checker.vars.len()).map(|var| checker.local(var, span)).collect();
            let kind = call(checker, args);
            let gives = signature.gives.clone();
            (Vec::new(), Some(Expr { kind, ty: gives.clone(), span }), gives)
        })
    }
}

/// The body of such a function: the call, whose errors go on to its caller.
pub(super) fn forward(kind: ExprKind, signature: &Signature, span: Span) -> ExprKind {
    if signature.raises.is_empty() {
        return kind;
    }
    let call = Expr { kind, ty: signature.gives.clone(), span };
    ExprKind::Handled {
        call: Box::new(call),
        raises: signature.raises.clone(),
        how: Rescue::Pass,
        exit: Exit::Caller,
    }
}
