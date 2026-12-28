//! What is called.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Mode, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::builtins::Function;
use crate::types::Type;

impl Checker {
    /// A call.
    pub fn call(&mut self, call: &tree::Expr) -> (ExprKind, Type) {
        let tree::ExprKind::Call { callee, args } = &call.kind else {
            return self.broken();
        };

        let name = match &callee.kind {
            tree::ExprKind::Name(name) => name,
            tree::ExprKind::Attribute { of, name } => {
                let path = match &of.kind {
                    tree::ExprKind::Name(of) if self.meaning(of).is_none() => self.taken_type(of),
                    _ => None,
                };
                return match path.map(str::to_owned) {
                    Some(path) => self.call_of_type(&path, name, args, call),
                    None => self.method(of, name, args, call),
                };
            }

            _ => {
                self.wrong(Kind::Type, callee.span, "only a function can be called");
                return self.not_called(args);
            }
        };

        if self.meaning(name).is_some() {
            let message = format!("`{name}` is a value here, and only a function can be called");
            self.wrong(Kind::Type, callee.span, message);
            return self.not_called(args);
        }

        if let Some(head) = self.heads.get(name).cloned() {
            return self.call_of(name, &head, args, call);
        }
        if let Some(taken) = self.taken.get(name).cloned() {
            return self.call_taken(name, &taken, args, call);
        }

        match Function::named(name) {
            Some(function) => self.builtin(function, args, call),
            None => {
                self.no_function(name, callee.span);
                self.not_called(args)
            }
        }
    }

    /// A call of a function or a class of this module.
    fn call_of(
        &mut self,
        name: &str,
        head: &Head,
        args: &[tree::Arg],
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        let is_raising = std::mem::take(&mut self.is_raising);
        if head.is_error && !is_raising {
            let message = format!("a `{name}` can only be made to be raised");
            self.wrong(Kind::Type, call.span, message);
        }

        let key = (None, name.to_owned());
        let (args, waiting) = self.arguments(&key, head, args, call.span);
        let name = name.to_owned();

        let kind = if head.is_class {
            ExprKind::Make { class: name, args }
        } else {
            let all: Vec<&Expr> = args.iter().collect();
            self.call_effects(&key, &all, &head.gives, call.span);
            ExprKind::Call { function: name, args }
        };
        self.called(kind, head, waiting, call)
    }

    /// `of.name(args)`, a method of the program. The program writes `of` as `written`.
    pub fn call_method(
        &mut self,
        (of, written): (Expr, &str),
        name: &str,
        head: &Head,
        args: &[tree::Arg],
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        let key = (Some(of.ty.to_string()), name.to_owned());
        let (args, waiting) = self.arguments(&key, head, args, call.span);
        let changes = head.receiver == Some(Mode::Mutable);

        let mut object = of.clone();
        if changes && self.need_place(&of) {
            self.change_by_call(&key, &of, written, of.span);
            object.kind = ExprKind::Lend(Box::new(of.clone()));
        }
        let all: Vec<&Expr> = std::iter::once(&object).chain(&args).collect();
        self.call_effects(&key, &all, &head.gives, call.span);

        let class = of.ty.to_string();
        let (name, of) = (name.to_owned(), Box::new(of));
        self.called(ExprKind::CallMethod { class, name, of, changes, args }, head, waiting, call)
    }

    /// A call with what happens when it fails, and the variables that get their values before.
    pub fn called(
        &mut self,
        mut kind: ExprKind,
        head: &Head,
        waiting: Vec<(VarId, Expr)>,
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        let (ty, span) = (head.gives.clone(), call.span);

        if !head.raises.is_empty() {
            let made = Expr { kind, ty: ty.clone(), span };
            (kind, _) = self.handled(made, &head.raises, &write_value(call));
        }

        // Arguments that were written in another order are worked out in that order.
        let call = waiting.into_iter().rev().fold(kind, |kind, (var, value)| {
            let body = Box::new(Expr { kind, ty: ty.clone(), span });
            ExprKind::Hold { var, value: Box::new(value), body }
        });
        (call, ty)
    }

    /// Whether a value that is to be changed has a place. If not, that is said.
    pub fn need_place(&mut self, of: &Expr) -> bool {
        if of.is_place() || of.ty == Type::Broken {
            return of.is_place();
        }

        let message = "this has no name, so nobody would see the change".to_owned();
        self.wrong_type(of.span, message, "give it one first", "own = ...".to_owned());
        false
    }

    /// Says that there is no function with this name.
    fn no_function(&mut self, name: &str, span: Span) {
        let known: Vec<String> = self.heads.keys().chain(self.taken.keys()).cloned().collect();
        let builtins = Function::ALL.iter().map(|(name, _)| *name);
        let names = known.iter().map(String::as_str).chain(builtins);

        self.unknown(span, format!("there is no function `{name}`"), name, names);
    }

    /// The result of a call that cannot be made. What is wrong with its arguments is still said.
    pub fn not_called(&mut self, args: &[tree::Arg]) -> (ExprKind, Type) {
        for arg in args {
            if !matches!(arg.value.kind, tree::ExprKind::Lambda(_)) {
                self.value(&arg.value);
            }
        }
        self.broken()
    }
}
