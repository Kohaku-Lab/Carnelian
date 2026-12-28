//! Calls of functions and methods of crates.

use std::ops::RangeInclusive;

use crate::imports::Shape;
use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper};
use crate::lower::names::name;
use crate::lower::values::Rep;
use crate::program::{self, ExprKind, RustCall};
use crate::source::Span;

/// The numbers that fit into every int of a crate, whatever its size.
const SMALL: RangeInclusive<i64> = 0..=127;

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
        self.given(made, &call.gives, span)
    }

    /// An argument, as Rust wants it.
    fn rust_arg(&mut self, arg: &program::Expr, shape: &Shape, span: Span) -> Expr {
        match (shape, &arg.kind) {
            _ if shape.is_other_int() => match arg.kind {
                ExprKind::Int(number) if SMALL.contains(&number) => Expr::Int(number),
                _ => {
                    let args = vec![self.plain(arg), self.line(span)];
                    self.help(Helper::Fit, args)
                }
            },
            (_, ExprKind::Give(_)) => self.plain(arg),
            _ => self.read(arg),
        }
    }

    /// What a crate gives at `span`, as the language has it, and how it is held.
    pub fn given(&mut self, made: Expr, shape: &Shape, span: Span) -> (Expr, Rep) {
        match shape {
            Shape::Int(name) => (self.int_of(made, name, span), Rep::Plain),
            Shape::Nothing | Shape::Bool | Shape::Float => (made, Rep::Plain),
            Shape::Text | Shape::Items(_) => (made, Rep::Slice),
            Shape::OwnText | Shape::List(_) | Shape::Type(_) => (made, Rep::New),
            Shape::TypeRef(_) => (made, Rep::Ref),

            Shape::Maybe(inner) => match &**inner {
                Shape::Int(name) if inner.is_other_int() => {
                    let value = Box::new(self.int_of(Expr::name("one"), name, span));
                    let closure = Expr::Closure { params: vec!["one".to_owned()], value };
                    (made.method("map", vec![closure]), Rep::Plain)
                }
                Shape::Text | Shape::Items(_) | Shape::TypeRef(_) => (made, Rep::Inside),
                _ => (made, Rep::New),
            },
        }
    }

    /// An int of a crate as one of the language. Only a `usize` can be too large for that.
    fn int_of(&mut self, number: Expr, name: &str, span: Span) -> Expr {
        match name {
            "i64" => number,
            "usize" => {
                let args = vec![number, self.line(span)];
                self.help(Helper::Count, args)
            }
            _ => number.cast("i64"),
        }
    }
}
