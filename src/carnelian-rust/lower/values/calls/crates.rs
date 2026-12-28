//! Calls of functions and methods of crates.

use crate::imports::Shape;
use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper};
use crate::lower::names::name;
use crate::lower::values::Rep;
use crate::program::{self, ExprKind, RustCall};
use crate::source::Span;

/// The largest number that fits into every int of a crate, whatever its size.
const SMALL: i64 = 127;

impl Lowerer<'_> {
    /// A call, and how its result is held.
    pub fn rust_call(&mut self, call: &RustCall, span: Span) -> (Expr, Rep) {
        let of = call.of.as_ref().map(|of| self.plain(of));
        let args = call.args.iter().zip(&call.takes);
        let args = args.map(|(arg, shape)| self.rust_arg(arg, shape, span)).collect();

        let made = match of {
            Some(of) => of.method(&name(&call.name), args),
            None => Expr::Call { function: call.name.clone(), args },
        };
        given(made, &call.gives)
    }

    /// An argument, as Rust wants it.
    fn rust_arg(&mut self, arg: &program::Expr, shape: &Shape, span: Span) -> Expr {
        match (shape, &arg.kind) {
            _ if shape.is_other_int() => match arg.kind {
                ExprKind::Int(number) if number <= SMALL => Expr::Int(number),
                _ => {
                    let args = vec![self.plain(arg), self.line(span)];
                    self.help(Helper::Fit, args)
                }
            },
            (_, ExprKind::Give(_)) => self.plain(arg),
            _ => self.read(arg),
        }
    }
}

/// What a crate gives, as the language has it, and how it is held.
pub fn given(made: Expr, shape: &Shape) -> (Expr, Rep) {
    match shape {
        _ if shape.is_other_int() => (made.cast("i64"), Rep::Plain),
        Shape::Nothing | Shape::Bool | Shape::Float | Shape::Int(_) => (made, Rep::Plain),
        Shape::Text | Shape::Items(_) => (made, Rep::Slice),
        Shape::OwnText | Shape::List(_) | Shape::Type(_) => (made, Rep::New),
        Shape::TypeRef(_) => (made, Rep::Ref),

        Shape::Maybe(inner) if inner.is_other_int() => {
            let value = Box::new(Expr::name("one").cast("i64"));
            let closure = Expr::Closure { params: vec!["one".to_owned()], value };
            (made.method("map", vec![closure]), Rep::Plain)
        }
        Shape::Maybe(inner) => match **inner {
            Shape::Text | Shape::Items(_) | Shape::TypeRef(_) => (made, Rep::Inside),
            _ => (made, Rep::New),
        },
    }
}
