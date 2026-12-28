//! Functions of the language.

use crate::check::checker::Checker;
use crate::check::values::calls::arguments::many;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::syntax::tree;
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
        let (takes, gives) = match function {
            Function::Float => ("float(x)", Type::Float),
            Function::Int => ("int(x)", Type::Int),
            Function::Len => ("len(xs)", Type::Int),
            Function::ReadText => ("read_text(path)", Type::Str),
            Function::WriteText => ("write_text(path, text)", Type::None),
        };

        let count = takes.split(',').count();
        if args.len() != count || args.iter().any(|arg| arg.name.is_some()) {
            let name = function.name();
            let message = format!("`{name}` takes {}, and gets {}", many(count), many(args.len()));
            self.wrong_type(call.span, message, "what it takes", takes.to_owned());
            return self.not_called(args);
        }

        let args: Vec<Expr> = args.iter().map(|arg| self.value(&arg.value)).collect();
        if args.iter().any(|arg| arg.ty == Type::Broken) {
            return (ExprKind::Broken, gives);
        }
        self.right_builtin(function, &args);

        let error = match (function, &args[0].ty) {
            (Function::Int | Function::Float, Type::Str) => "ParseError",
            (Function::ReadText | Function::WriteText, _) => "IoError",
            _ => return (ExprKind::Builtin { function, args }, gives),
        };
        let kind = ExprKind::Builtin { function, args };
        let made = Expr { kind, ty: gives, span: call.span };
        self.handled(made, &[error.to_owned()], &write_value(call))
    }

    /// Checks that a function of the language gets what it works with.
    fn right_builtin(&mut self, function: Function, args: &[Expr]) {
        for arg in args {
            let (fits, works) = match function {
                Function::Len => {
                    (matches!(arg.ty, Type::List(_) | Type::Str), "counts a list or a str")
                }
                Function::Int | Function::Float => {
                    let fits = arg.ty.is_number() || matches!(arg.ty, Type::Bool | Type::Str);
                    (fits, "takes a number or a str")
                }
                Function::ReadText | Function::WriteText => (arg.ty == Type::Str, "takes a str"),
            };

            if !fits {
                let message = format!("`{}` {works}, and this is {}", function.name(), arg.ty);
                self.wrong(Kind::Type, arg.span, message);
            }
        }
    }
}
