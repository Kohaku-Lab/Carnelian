//! Functions of the language.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper};
use crate::lower::values::{Lowered, Rep};
use crate::program::{self, ExprKind};
use crate::source::Span;
use crate::types::builtins::Function;
use crate::types::Type;

impl Lowerer<'_> {
    /// `function(args)`.
    pub fn builtin(
        &mut self,
        function: Function,
        args: &[program::Expr],
        span: Span,
    ) -> (Expr, Rep) {
        match function {
            Function::Print => return (self.printed(args), Rep::New),
            Function::PrintWith(first) => return (self.print_with(args, first), Rep::New),
            Function::Input => {
                let prompt = self.shown(&args[0]);
                return (self.help(Helper::Input, vec![prompt]), Rep::New);
            }

            Function::Min | Function::Max => return self.best(function, args, span),
            Function::ReadBytes => {
                let path = self.read(&args[0]);
                return (Expr::call("std::fs::read", path), Rep::New);
            }

            Function::WriteBytes => {
                let args = args.iter().map(|arg| self.read(arg)).collect();
                return (Expr::Call { function: "std::fs::write".to_owned(), args }, Rep::New);
            }
            Function::ReadText => return (self.with_texts(Helper::ReadText, args), Rep::New),
            Function::WriteText => return (self.with_texts(Helper::WriteText, args), Rep::New),
            _ => {}
        }

        self.builtin_value(function, args, span)
    }

    /// A function acting on its first argument.
    fn builtin_value(
        &mut self,
        function: Function,
        args: &[program::Expr],
        span: Span,
    ) -> (Expr, Rep) {
        let first = &args[0];
        match function {
            Function::Ord => {
                let helper = if first.ty == Type::Bytes { Helper::OrdByte } else { Helper::Ord };
                let args = vec![self.read(first), self.line(span)];
                (self.help(helper, args), Rep::Plain)
            }
            Function::Chr => {
                let args = vec![self.plain(first), self.line(span)];
                (self.help(Helper::Chr, args), Rep::New)
            }

            Function::Hash => (self.hash(first), Rep::Plain),

            Function::BigInt => (self.bigint(first, span), Rep::New),
            Function::Abs if first.ty == Type::BigInt => {
                (Expr::call("carnelian_std::bigint::absolute", self.read(first)), Rep::New)
            }
            Function::Round if first.ty == Type::BigInt => (self.owned(first), Rep::New),
            Function::Sum if matches!(&first.ty, Type::List(item) if **item == Type::BigInt) => {
                let iter = self.read(first).method("iter", vec![]);
                (iter.method("sum::<carnelian_std::bigint::BigInt>", vec![]), Rep::New)
            }

            Function::Int => (self.int(args, span), Rep::Plain),
            Function::Float => (self.float(args), Rep::Plain),
            Function::Str => self.str(first),
            Function::Repr => (self.repr_text(first), Rep::New),
            Function::Len => (self.len(first), Rep::Plain),
            Function::Clone => (self.asked_for(first), Rep::New),
            Function::Dict => (self.contents(first), Rep::New),

            Function::Bytes => match &first.ty {
                Type::List(item) if **item == Type::Int => {
                    let args = vec![self.read(first), self.line(span)];
                    (self.help(Helper::ToBytes, args), Rep::New)
                }
                _ => (self.owned(first), Rep::New),
            },

            _ => (self.number(function, first, span), Rep::Plain),
        }
    }

    /// `int(value)`.
    fn int(&mut self, args: &[program::Expr], span: Span) -> Expr {
        match &args[0].ty {
            Type::Int => self.plain(&args[0]),
            Type::BigInt => {
                let arg = self.read(&args[0]);
                self.checked_big("integer", vec![arg], span)
            }

            Type::Bool => self.plain(&args[0]).cast("i64"),
            Type::Float => {
                let args = vec![self.plain(&args[0]), self.line(span)];
                self.help(Helper::Whole, args)
            }
            _ => self.with_texts(Helper::ParseInt, args),
        }
    }

    /// `float(value)`.
    fn float(&mut self, args: &[program::Expr]) -> Expr {
        match &args[0].ty {
            Type::Float => self.plain(&args[0]),
            Type::Bool => self.plain(&args[0]).cast("i64").cast("f64"),
            Type::Int | Type::BigInt => self.float_of(&args[0]),
            _ => self.with_texts(Helper::ParseFloat, args),
        }
    }

    /// The spelling of a value, including the quotes around text.
    fn repr_text(&mut self, value: &program::Expr) -> Expr {
        if matches!(value.kind, ExprKind::Nothing) {
            return Expr::Text("None".to_owned()).to_text();
        }
        if super::has_bytes(&value.ty) {
            return self.shown_bytes(value);
        }
        if matches!(value.ty, Type::Rust(_))
            || value.ty.key().is_some_and(|n| self.errors.contains(n))
        {
            return self.plain(value).method("to_string", vec![]);
        }

        self.is_shown(&value.ty);
        let arg = match value.ty {
            Type::Maybe(_) => self.read(value).borrow(),
            _ => self.shown_item(value),
        };
        self.help(Helper::Repr, vec![arg])
    }

    /// `str(value)`.
    fn str(&mut self, value: &program::Expr) -> (Expr, Rep) {
        match &value.ty {
            Type::Str => {
                let Lowered { expr, rep } = self.value(value);
                (expr, rep)
            }
            Type::Int | Type::BigInt | Type::Rust(_) | Type::Distinct(..) => {
                (self.plain(value).method("to_string", vec![]), Rep::New)
            }

            Type::Bool => (self.shown(value), Rep::Slice),
            ty if ty.key().is_some_and(|name| self.errors.contains(name)) => {
                (self.plain(value).method("to_string", vec![]), Rep::New)
            }
            _ => (self.shown(value), Rep::New),
        }
    }

    /// `hash(value)`.
    pub fn hash(&mut self, value: &program::Expr) -> Expr {
        match &value.kind {
            ExprKind::Tuple(parts) => {
                let parts = parts.iter().map(|part| self.hash(part)).collect();
                self.help(Helper::HashAll, vec![Expr::Array(parts).borrow()])
            }
            ExprKind::CallMethod { name, .. } if name == "__hash__" => {
                let value = self.plain(value);
                self.help(Helper::HashOwn, vec![value])
            }

            _ if matches!(value.ty, Type::Tuple(_)) => self.hash_parts(value),
            _ if value.ty == Type::BigInt => {
                Expr::call("carnelian_std::bigint::hash", self.read(value))
            }

            _ if matches!(value.ty, Type::Distinct(..)) => {
                let field = Expr::Field { of: Box::new(self.plain(value)), name: "0".to_owned() };
                let part = if value.ty.is_plain() {
                    field.cast("i64").borrow()
                } else {
                    field.method("as_str", vec![])
                };
                self.help(Helper::Hash, vec![part])
            }

            _ if value.ty.is_plain() => {
                let value = self.plain(value).borrow();
                self.help(Helper::Hash, vec![value])
            }
            _ => {
                let value = self.read_exactly(value);
                self.help(Helper::Hash, vec![value])
            }
        }
    }

    /// The hash of a tuple already evaluated into a slot, including nested tuples.
    fn hash_parts(&mut self, value: &program::Expr) -> Expr {
        let Type::Tuple(parts) = &value.ty else { unreachable!() };
        let hashes = parts
            .iter()
            .enumerate()
            .map(|(at, ty)| {
                let kind = ExprKind::Part { of: Box::new(value.clone()), at };
                self.hash(&program::Expr { kind, ty: ty.clone(), span: value.span })
            })
            .collect();
        self.help(Helper::HashAll, vec![Expr::Array(hashes).borrow()])
    }

    /// A function that makes one number of another, or of a list.
    fn number(&mut self, function: Function, value: &program::Expr, span: Span) -> Expr {
        if let (Function::Sum, ExprKind::Comprehension(made)) = (function, &value.kind) {
            return self.total(made, span);
        }
        let line = self.line(span);

        match (function, &value.ty) {
            (Function::Abs, Type::Int) => {
                let args = vec![self.plain(value), line];
                self.help(Helper::Abs, args)
            }
            (Function::Abs, _) => Expr::call("f64::abs", self.plain(value)),
            (Function::Round, Type::Int) => self.plain(value),
            (Function::Round, _) => {
                let args = vec![self.plain(value), line];
                self.help(Helper::Round, args)
            }

            (_, Type::List(item)) if **item == Type::Int => {
                let args = vec![self.read(value), line];
                self.help(Helper::Sum, args)
            }
            _ => {
                let args = vec![self.read(value)];
                self.help(Helper::SumFloats, args)
            }
        }
    }

    /// A call of a helper that reads texts.
    fn with_texts(&mut self, helper: Helper, args: &[program::Expr]) -> Expr {
        let args = args.iter().map(|one| self.read(one)).collect();
        self.help(helper, args)
    }
}
