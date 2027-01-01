//! Functions of the language.

use crate::check::checker::Checker;
use crate::check::values::calls::counts::{optional, written};
use crate::check::values::fitting::fitted;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::{tree, write_value};
use crate::types::builtins::Function;
use crate::types::{Size, Type};

impl Checker {
    /// `function(args)`, which the program writes as `call`.
    pub fn builtin(
        &mut self,
        function: Function,
        args: &[tree::Arg],
        wanted: Option<&Type>,
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        if function.is_source() {
            return self.only_a_source(call, function.name());
        }
        match function {
            Function::Sorted => return self.sorted(args, call),
            Function::IsInstance => return self.is_instance(args, call),
            Function::Input | Function::Ord | Function::Chr | Function::Print => {
                return self.text_call(function, args, call)
            }
            _ => {}
        }

        let named = args.iter().any(|arg| arg.name.is_some());
        if named && matches!(function, Function::Min | Function::Max) {
            return self.best_options(function, args, call);
        }

        if !self.builtin_count(function, written(function), args.len(), call.span) {
            return self.not_called(args);
        }

        match function {
            Function::Any | Function::All => {
                let test = self.test(function == Function::All, &args[0].value, call.span);
                (test, Type::Bool)
            }
            Function::Base(code) => self.base_text(code, &args[0].value),
            Function::List => self.new_list(&args[0].value, call.span),
            Function::Dict => self.new_dict(&args[0].value, wanted, call.span),
            _ => self.call_values(function, args, call, wanted),
        }
    }

    /// A builtin whose arguments are ordinary values.
    fn call_values(
        &mut self,
        function: Function,
        args: &[tree::Arg],
        call: &tree::Expr,
        wanted: Option<&Type>,
    ) -> (ExprKind, Type) {
        if function == Function::Sum && args.len() == 2 {
            return self.seeded_sum(&args[0].value, &args[1].value);
        }

        let function = if function == Function::Int
            && args.len() == 1
            && self.numbers.integer() == Type::BigInt
        {
            Function::BigInt
        } else {
            function
        };

        let args = self.given_to(function, args);
        match function {
            Function::Pow if args.len() == 3 => self.modular_power(args),
            Function::Pow => {
                self.calculated(tree::Op::Power, args[0].clone(), args[1].clone(), call.span)
            }
            Function::Divmod => self.divmod(args[0].clone(), args[1].clone(), call.span, wanted),
            Function::Min | Function::Max => self.best(function, args, call),
            _ => self.of_values(function, args, call),
        }
    }

    /// The values that a function gets, of which one that is gone through is a list.
    fn given_to(&mut self, function: Function, args: &[tree::Arg]) -> Vec<Expr> {
        let takes_list = function == Function::Bytes
            || (matches!(function, Function::Min | Function::Max) && args.len() == 1);

        let mut given = Vec::new();
        for (i, arg) in args.iter().enumerate() {
            let value = &arg.value;
            if let (1, Some((name, Some(ty)))) = (i, optional(function)) {
                let why = |got: &Type| format!("`{name}` takes {ty}, not {got}");
                if ty == Type::Int && self.numbers.integer() == Type::BigInt {
                    given.push(self.place(value));
                } else {
                    given.push(self.expected(value, &ty, why));
                }
                continue;
            }

            given.push(match function {
                Function::Sum => self.sum_items(value),
                Function::Bytes => self.byte_items(value),
                Function::Int if args.len() == 2 => self.digits_in(value),
                _ if takes_list => self.as_list(value),
                Function::BigInt => self.value_as(value, Some(&Type::BigInt)),
                Function::Hash => super::numbers::hash_value(self.value(value)),

                Function::Str | Function::Repr => {
                    crate::check::values::stored_numbers(self.value(value))
                }
                _ => self.value(value),
            });
        }
        given
    }

    /// Each byte is checked as a machine integer, without changing the source list.
    fn byte_items(&mut self, value: &tree::Expr) -> Expr {
        let list = self.as_list(value);
        if matches!(&list.ty, Type::List(item) if **item == Type::Sized(Size::I32)) {
            return self.all_widened(list);
        }
        list
    }

    /// `list(value)`, which is always a new list.
    fn new_list(&mut self, value: &tree::Expr, _span: Span) -> (ExprKind, Type) {
        let list = self.as_list(value);
        let ty = list.ty.clone();

        match list.kind {
            ExprKind::Comprehension(_) | ExprKind::Broken => (list.kind, list.ty),
            _ => (ExprKind::Slice { of: Box::new(list), from: None, to: None, step: None }, ty),
        }
    }

    /// The type of what a function of the language gives for a value of the type `first`.
    fn what_it_gives(&self, function: Function, first: &Type, count: usize) -> Type {
        match function {
            Function::Int if *first == Type::Str => self.numbers.integer(),
            Function::Float if *first == Type::Str => self.numbers.floating(),
            Function::Abs => first.clone(),
            Function::Round if count == 2 || *first == Type::BigInt => first.clone(),
            Function::BigInt => Type::BigInt,
            Function::Clone => self.of_its_own(first),
            Function::Float => Type::Float,
            Function::Str | Function::Repr | Function::ReadText => Type::Str,
            Function::Bytes | Function::ReadBytes => Type::Bytes,
            Function::Print | Function::WriteBytes | Function::WriteText => Type::None,

            Function::Sum => match first {
                Type::List(item) => (**item).clone(),
                _ => Type::Broken,
            },

            _ => Type::Int,
        }
    }

    /// A function of the language that got the right number of values.
    fn of_values(
        &mut self,
        function: Function,
        args: Vec<Expr>,
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        // An object says some of it itself.
        if let Some(value) = self.conversion(function, &args, call.span) {
            return (value.kind, value.ty);
        }
        let args = match (function, args.as_slice()) {
            (Function::Int | Function::Float, [arg]) if matches!(arg.ty, Type::Distinct(..)) => {
                let wanted = self.what_it_gives(function, &arg.ty, 1);
                return self.scalar_inside(arg, wanted, call.span);
            }

            (Function::Str, _) => args.into_iter().map(|arg| self.as_text(arg)).collect(),

            (Function::Hash, [of]) if of.ty.key().is_some() => {
                self.special(of, "__hash__", Vec::new(), call.span).map_or(args, |one| vec![one])
            }
            _ => args,
        };

        let first = args.first().map_or(Type::None, |arg| arg.ty.clone());
        let gives = self.what_it_gives(function, &first, args.len());
        if function == Function::Clone {
            self.check_iterator_copy(&first, call.span);
            self.copies_deeply(&gives, call.span);
        }

        if args.iter().any(|arg| arg.ty == Type::Broken) {
            return (ExprKind::Broken, gives);
        }
        if function == Function::WriteBytes {
            self.path_and_bytes(&args, call.span);
        } else if optional(function).is_some() {
            self.right_value(function, &args[0]);
        } else {
            args.iter().for_each(|arg| self.right_value(function, arg));
        }

        let function = self.copier(function, &first);
        let error = match (function, &first) {
            (Function::BigInt | Function::Int | Function::Float, Type::Str) => "ParseError",
            (Function::ReadText | Function::WriteText, _) => "IoError",
            (Function::ReadBytes | Function::WriteBytes, _) => "IoError",
            _ => return (ExprKind::Builtin { function, args }, gives),
        };
        let kind = ExprKind::Builtin { function, args };
        let made = Expr { kind, ty: gives, span: call.span };
        self.handled(made, &[error.to_owned()], &write_value(call))
    }

    /// Checks that `write_bytes` gets a path and bytes.
    fn path_and_bytes(&mut self, args: &[Expr], span: Span) {
        let types: Vec<&Type> = args.iter().map(|arg| &arg.ty).collect();
        if types != [&Type::Str, &Type::Bytes] {
            let message = "`write_bytes` takes a path and bytes".to_owned();
            let write = "write_bytes(path, text.encode())".to_owned();
            self.wrong_type(span, message, "how it is written", write);
        }
    }

    /// Checks that a function of the language gets what it works with.
    fn right_value(&mut self, function: Function, arg: &Expr) {
        let (ty, name) = (&arg.ty, function.name());

        let (fits, works) = match function {
            Function::Len => {
                let has_length = match ty {
                    Type::List(_) | Type::Dict(..) | Type::Set(_) => true,
                    ty => matches!(ty, Type::Str | Type::Bytes),
                };
                (has_length, "counts a list, a dict, a set or a str")
            }
            Function::Sum => {
                let is_right = matches!(ty, Type::List(item) if item.is_number());
                (is_right, "adds up a list of int or float")
            }

            Function::Bytes => {
                let is_right = matches!(ty, Type::List(item) if matches!(**item, Type::Int | Type::BigInt | Type::Sized(Size::U8)));
                (is_right, "takes ints from 0 to 255")
            }

            Function::Repr if matches!(arg.kind, ExprKind::Nothing) => return,
            Function::Print | Function::Str => return self.need_text(arg),
            Function::Repr => return self.need_repr(arg),
            Function::Abs | Function::Round => (ty.is_number(), "takes a number"),
            Function::Hash => {
                (super::numbers::has_number(arg), "takes integers, text, bytes or their tuples")
            }

            Function::BigInt | Function::Int | Function::Float => {
                (ty.has_text(), "takes a number or a str")
            }
            Function::ReadBytes | Function::ReadText | Function::WriteText => {
                (*ty == Type::Str, "takes a str")
            }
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
                let ty = self.common(&args).unwrap_or(Type::Broken);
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
