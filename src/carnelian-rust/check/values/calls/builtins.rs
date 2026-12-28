//! Functions of the language.

use crate::check::checker::Checker;
use crate::check::values::calls::arguments::many;
use crate::check::values::collections::common;
use crate::check::values::value::fitted;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree::{self, Pattern};
use crate::syntax::write_value;
use crate::types::builtins::Function;
use crate::types::Type;

impl Checker {
    /// `function(args)`, which the program writes as `call`.
    pub fn builtin(
        &mut self,
        function: Function,
        args: &[tree::Arg],
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        if function.is_source() {
            return self.only_a_source(call, function.name());
        }
        if function == Function::Sorted {
            return self.sorted(args, call);
        }

        // How many values it gets.
        let is_right = match function {
            Function::Print => true,
            Function::Min | Function::Max => !args.is_empty(),
            Function::WriteText => args.len() == 2,
            _ => args.len() == 1,
        };

        if !is_right || args.iter().any(|arg| arg.name.is_some()) {
            let (name, written) = (function.name(), written(function));
            let (count, given) = (many(written.split(", ").count()), many(args.len()));
            let message = format!("`{name}` takes {count}, and gets {given}");
            self.wrong_type(call.span, message, "what it takes", written.to_owned());
            return self.not_called(args);
        }

        if let Function::Any | Function::All = function {
            let one = one_by_one(&args[0].value);
            return (self.test(function == Function::All, &one, call.span), Type::Bool);
        }
        if function == Function::List {
            return self.new_list(&args[0].value, call.span);
        }

        let takes_list = match function {
            Function::Sum => true,
            Function::Min | Function::Max => args.len() == 1,
            _ => false,
        };

        let args = args.iter().map(|arg| match takes_list {
            true => self.as_list(&arg.value),
            false => self.value(&arg.value),
        });
        let args: Vec<Expr> = args.collect();
        match function {
            Function::Min | Function::Max => self.best(function, args, call),
            _ => self.of_values(function, args, call),
        }
    }

    /// `list(value)`, which is always a new list.
    fn new_list(&mut self, value: &tree::Expr, span: Span) -> (ExprKind, Type) {
        let list = self.as_list(value);
        let ty = list.ty.clone();

        match list.kind {
            ExprKind::Comprehension(_) | ExprKind::Broken => self.passed_on(list, span),
            _ => (ExprKind::Slice { of: Box::new(list), from: None, to: None }, ty),
        }
    }

    /// A function of the language that got the right number of values.
    fn of_values(
        &mut self,
        function: Function,
        args: Vec<Expr>,
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        let first = args.first().map_or(Type::None, |arg| arg.ty.clone());

        let gives = match function {
            Function::Abs | Function::Clone => first.clone(),
            Function::Float => Type::Float,
            Function::Str | Function::ReadText => Type::Str,
            Function::Print | Function::WriteText => Type::None,
            Function::Sum => match &first {
                Type::List(item) => (**item).clone(),
                _ => Type::Broken,
            },
            _ => Type::Int,
        };

        if args.iter().any(|arg| arg.ty == Type::Broken) {
            return (ExprKind::Broken, gives);
        }
        args.iter().for_each(|arg| self.right_value(function, arg));

        let error = match (function, &first) {
            (Function::Int | Function::Float, Type::Str) => "ParseError",
            (Function::ReadText | Function::WriteText, _) => "IoError",
            _ => return (ExprKind::Builtin { function, args }, gives),
        };
        let kind = ExprKind::Builtin { function, args };
        let made = Expr { kind, ty: gives, span: call.span };
        self.handled(made, &[error.to_owned()], &write_value(call))
    }

    /// Checks that a function of the language gets what it works with.
    fn right_value(&mut self, function: Function, arg: &Expr) {
        let (ty, name) = (&arg.ty, function.name());

        let (fits, works) = match function {
            Function::Len => {
                let has_length = matches!(ty, Type::List(_) | Type::Dict(..) | Type::Str);
                (has_length, "counts a list, a dict or a str")
            }
            Function::Sum => {
                let is_right = matches!(ty, Type::List(item) if item.is_number());
                (is_right, "adds up a list of int or float")
            }

            Function::Print | Function::Str => return self.need_text(arg),
            Function::Abs | Function::Round => (ty.is_number(), "takes a number"),
            Function::Int | Function::Float => (ty.has_text(), "takes a number or a str"),
            Function::ReadText | Function::WriteText => (*ty == Type::Str, "takes a str"),
            _ => (*ty != Type::None, "takes a value"),
        };
        if !fits {
            self.wrong(Kind::Type, arg.span, format!("`{name}` {works}, and this is {ty}"));
        }
    }

    /// `min(...)` or `max(...)`, of several values or of one list.
    fn best(
        &mut self,
        function: Function,
        mut args: Vec<Expr>,
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        let ty = match args.as_slice() {
            [list] => self.need_list(list, "one value alone has to be"),
            _ => {
                let ty = common(&args).unwrap_or(Type::Broken);
                args = args.into_iter().map(|arg| fitted(arg, &ty)).collect();

                for arg in args.iter().filter(|arg| !ty.takes(&arg.ty)) {
                    let message = format!("the first is {ty}, and this is {}", arg.ty);
                    self.wrong(Kind::Type, arg.span, message);
                }
                ty
            }
        };

        self.need_order(&ty, call.span, "sort them by something first");
        (ExprKind::Builtin { function, args }, ty)
    }
}

/// How a function of the language is written.
fn written(function: Function) -> &'static str {
    match function {
        Function::Abs => "abs(x)",
        Function::All => "all(x > 0 for x in xs)",
        Function::Any => "any(x > 0 for x in xs)",
        Function::Clone => "clone(x)",
        Function::Float => "float(x)",
        Function::Int => "int(x)",
        Function::Len => "len(xs)",
        Function::List => "list(xs)",

        Function::Max => "max(xs)",
        Function::Min => "min(xs)",
        Function::ReadText => "read_text(path)",
        Function::Round => "round(x)",
        Function::Str => "str(x)",
        Function::Sum => "sum(xs)",
        Function::WriteText => "write_text(path, text)",
        _ => "print(x)",
    }
}

/// The items of what `any` or `all` looks at, each with what is asked of it.
fn one_by_one(value: &tree::Expr) -> tree::Comprehension {
    if let tree::ExprKind::Generator(one) | tree::ExprKind::Comprehension(one) = &value.kind {
        return (**one).clone();
    }

    let name = tree::Name { text: "one".to_owned(), span: value.span };
    let element = tree::Expr { kind: tree::ExprKind::Name(name.text.clone()), span: value.span };
    let (target, source) = (Pattern::Name(name), value.clone());
    tree::Comprehension { element, each: tree::Each { target, source, conditions: Vec::new() } }
}
