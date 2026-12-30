//! Calls of functions and methods of crates.

use crate::imports::Shape;
use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Stmt};
use crate::lower::names::name;
use crate::lower::types::owned;
use crate::lower::values::calls::functions::block;
use crate::lower::values::Rep;
use crate::program::{self, ExprKind, FileCall, RustCall, RustName};
use crate::source::Span;
use crate::types::Type;

impl Lowerer<'_> {
    /// A call and how its result is held before error handling.
    pub fn rust_call(&mut self, call: &RustCall, span: Span) -> (Expr, Rep) {
        let args = call.args.iter().zip(&call.takes);
        let args: Vec<Expr> = args.map(|(arg, shape)| self.rust_arg(arg, shape, span)).collect();
        let brackets = in_brackets(&call.types);

        let made = self.rust_expression(call, args, &brackets);
        let made = if call.is_async { made.awaited() } else { made };
        match call.raises {
            true => (made, Rep::New),
            false => self.given(made, &call.gives, span),
        }
    }

    /// The Rust expression before waiting for it or converting its result.
    fn rust_expression(&mut self, call: &RustCall, args: Vec<Expr>, brackets: &str) -> Expr {
        match (&call.name, &call.of) {
            (RustName::Range, _) => {
                let [from, to] = args.try_into().expect("a checked range has two ends");
                Expr::Range { from: Box::new(from), to: Some(Box::new(to)) }
            }

            (RustName::OfTrait(path, method), Some(of)) => {
                let function = format!("{path}::{}{brackets}", name(method));
                let (lines, args) = self.with_value(of, call, args);
                block(lines, Expr::Call { function, args })
            }
            (RustName::OfFile(what), Some(of)) => {
                let (lines, args) = self.with_value(of, call, args);
                block(lines, self.file_call(*what, args))
            }
            (RustName::OfFile(what), None) => self.file_call(*what, args),

            (RustName::Method(method), Some(of)) => {
                let of = match &of.kind {
                    ExprKind::Lend(of) => self.place(of).expr,
                    _ => self.plain(of),
                };
                without_a_mark(of).method(&format!("{}{brackets}", name(method)), args)
            }

            (RustName::Constant(path), _) => Expr::name(path),
            (RustName::Field(field), Some(of)) => lent_field(self.plain(of), field, &call.gives),

            (RustName::Associated(ty, path, method), _) => {
                let function = format!("<{} as {path}>::{}{brackets}", owned(ty), name(method));
                Expr::Call { function, args }
            }
            (RustName::OfType(path, types, function), _) => {
                let owner = crate::lower::types::owner(path, types.as_deref());
                let function = format!("{owner}::{}{brackets}", name(function));
                Expr::Call { function, args }
            }

            (RustName::Path(path) | RustName::Tuple(path) | RustName::Method(path), _)
            | (RustName::OfTrait(_, path) | RustName::Field(path), _) => {
                Expr::Call { function: format!("{path}{brackets}"), args }
            }
        }
    }

    /// The arguments of a function that gets `of` as its first one, with the lines that have to come before.
    fn with_value(
        &mut self,
        of: &program::Expr,
        call: &RustCall,
        args: Vec<Expr>,
    ) -> (Vec<Stmt>, Vec<Expr>) {
        // Rust lends the value before it works out the others.
        let (lines, args) = match &of.kind {
            ExprKind::Lend(of) => {
                self.before(of, &call.args.iter().collect::<Vec<_>>(), args, false)
            }
            _ => (Vec::new(), args),
        };

        let of = match &of.kind {
            ExprKind::Lend(of) => self.lend_receiver(of),
            ExprKind::Give(_) => self.plain(of),
            _ => self.read(of),
        };
        (lines, std::iter::once(of).chain(args).collect())
    }

    /// What the language does with a file, or with something else that ends.
    fn file_call(&mut self, what: FileCall, mut args: Vec<Expr>) -> Expr {
        let helper = match what {
            FileCall::Open => Helper::Open,
            FileCall::Create | FileCall::Append => {
                let keeps = what == FileCall::Append;
                args.push(Expr::name(if keeps { "true" } else { "false" }));
                Helper::OpenTo
            }

            FileCall::Read => Helper::Read,
            FileCall::Lines => Helper::Lines,
            FileCall::Write => Helper::Write,
            FileCall::Close => Helper::Close,
            FileCall::Drop => return Expr::Call { function: "std::mem::drop".to_owned(), args },
        };
        self.help(helper, args)
    }

    /// An argument, as Rust wants it.
    fn rust_arg(&mut self, arg: &program::Expr, shape: &Shape, span: Span) -> Expr {
        // What is only looked at does not have to be given away.
        let inner = match &arg.kind {
            ExprKind::Give(inner) => inner,
            _ => arg,
        };

        match shape {
            Shape::Int(name) if shape.is_other_int() => self.fitting(inner, name, span),
            Shape::SmallFloat => self.plain(inner).cast("f32"),
            Shape::Path => Expr::call("std::path::Path::new", self.read(inner)),
            Shape::Text => self.read(inner),

            Shape::Char => match &inner.kind {
                ExprKind::Text(text) => Expr::Name(format!("{:?}", text.chars().next().unwrap())),
                _ => unreachable!("Rust char arguments are single-character literals"),
            },
            Shape::Array { borrowed, .. } => self.byte_array(inner, *borrowed),
            Shape::Bytes => without_a_copy(match inner.kind {
                ExprKind::Bytes(_) => self.plain(inner),
                _ => self.read_exactly(inner),
            }),

            Shape::Function(one) if one.bounds.is_static => self.retained(inner, one.takes.len()),
            Shape::Function(_) if matches!(inner.kind, ExprKind::Closure(_)) => self.plain(inner),
            Shape::Function(_) => self.borrowed_callback(inner),

            Shape::Seen(one) if matches!(**one, Shape::OwnText | Shape::OwnBytes) => {
                self.owned(inner).borrow()
            }
            Shape::Seen(_) if inner.ty.is_plain() => self.plain(inner).borrow(),
            Shape::Maybe(one) if one.is_other_int() => {
                let args = vec![Expr::name("one"), self.line(span)];
                let value = Box::new(self.help(Helper::Fit, args));
                let closure = Expr::Closure { params: vec!["one".to_owned()], value };
                self.plain(inner).method("map", vec![closure])
            }

            _ => match arg.kind {
                ExprKind::Give(_) | ExprKind::Lend(_) => self.plain(arg),
                _ => self.read(arg),
            },
        }
    }

    /// An int as one of another size, which has this name.
    fn fitting(&mut self, arg: &program::Expr, name: &str, span: Span) -> Expr {
        match arg.kind {
            ExprKind::Int(number) if fits(number, name) => Expr::Int(number),
            _ => {
                let args = vec![self.plain(arg), self.line(span)];
                self.needs(Helper::Fit);
                Expr::HelpAs { helper: Helper::Fit, ty: name.to_owned(), args }
            }
        }
    }

    /// What a crate gives at `span`, as the language has it, and how it is held.
    pub fn given(&mut self, made: Expr, shape: &Shape, span: Span) -> (Expr, Rep) {
        match shape {
            Shape::Int(name) => (self.int_of(made, name, span), Rep::Plain),
            Shape::SmallFloat => (Expr::call("f64::from", made), Rep::Plain),
            Shape::Char => (Expr::call("String::from", made), Rep::New),
            Shape::EitherText | Shape::EitherBytes => (made.method("into_owned", vec![]), Rep::New),
            Shape::Buffer => (Expr::call("Vec::<u8>::from", made), Rep::New),
            Shape::Array { .. } => (made.method("to_vec", vec![]), Rep::New),
            Shape::Nothing | Shape::Bool | Shape::Float => (made, Rep::Plain),

            Shape::Path => (made.method("to_path_buf", vec![]), Rep::New),
            Shape::Text | Shape::Items(_) | Shape::Bytes => (made, Rep::Slice),
            Shape::TypeRef(..) | Shape::TypeMut(..) | Shape::OpenRef(_) => (made, Rep::Ref),
            Shape::Seen(inner) if is_small(inner) => (made.deref(), Rep::Plain),
            Shape::Seen(_) => (made, Rep::Ref),

            Shape::Maybe(inner) => match &**inner {
                Shape::Seen(one) if is_small(one) => (made.method("copied", vec![]), Rep::Plain),
                Shape::Seen(one) if matches!(**one, Shape::OwnText) => {
                    (made.method("map", vec![Expr::name("String::as_str")]), Rep::Inside)
                }
                Shape::Seen(one) if matches!(**one, Shape::List(_)) => {
                    (made.method("map", vec![Expr::name("Vec::as_slice")]), Rep::Inside)
                }
                Shape::Text | Shape::Items(_) | Shape::Bytes => (made, Rep::Inside),
                Shape::TypeRef(..) | Shape::Seen(_) => (made, Rep::Inside),

                inner => match self.given(Expr::name("one"), inner, span) {
                    (Expr::Name(_), rep) => (made, rep),
                    (value, rep) => {
                        let (params, value) = (vec!["one".to_owned()], Box::new(value));
                        (made.method("map", vec![Expr::Closure { params, value }]), rep)
                    }
                },
            },
            _ => (made, Rep::New),
        }
    }

    /// An int of a crate as one of the language. Only a large one can be too large for that.
    fn int_of(&mut self, number: Expr, name: &str, span: Span) -> Expr {
        match name {
            "i64" => number,
            "usize" | "u64" | "u128" | "i128" => {
                let args = vec![number, self.line(span)];
                self.help(Helper::Count, args)
            }
            _ => number.cast("i64"),
        }
    }
}

/// The field `field` of a value, as the shape `gives` lends it.
fn lent_field(of: Expr, field: &str, gives: &Shape) -> Expr {
    let made = Expr::Field { of: Box::new(of), name: name(field) };
    match gives {
        Shape::Text => made.method("as_str", vec![]),
        Shape::Bytes | Shape::Items(_) => made.method("as_slice", vec![]),
        Shape::TypeRef(..) | Shape::OpenRef(_) => made.borrow(),
        _ => made,
    }
}

/// A value whose method is called. Rust lends a field by itself there.
fn without_a_mark(of: Expr) -> Expr {
    match of {
        Expr::Borrow(field) if matches!(*field, Expr::Field { .. }) => *field,
        of => of,
    }
}

/// Whether a number fits into an int of Rust with this name, on every machine.
fn fits(number: i64, name: &str) -> bool {
    match name {
        "i8" => i8::try_from(number).is_ok(),
        "i16" | "isize" => i16::try_from(number).is_ok(),
        "i32" => i32::try_from(number).is_ok(),
        "u8" => u8::try_from(number).is_ok(),
        "u16" | "usize" => u16::try_from(number).is_ok(),
        "u32" => u32::try_from(number).is_ok(),
        "u64" | "u128" => number >= 0,
        _ => true,
    }
}

/// The bytes that a copy is made of, where they are only looked at.
fn without_a_copy(bytes: Expr) -> Expr {
    let of = match &bytes {
        Expr::Method { on, name, .. } if name == "as_slice" => match &**on {
            Expr::Method { on, name, .. } if name == "to_vec" => Some((**on).clone()),
            _ => None,
        },
        _ => None,
    };
    let bytes = of.unwrap_or(bytes);
    match &bytes {
        Expr::Method { on, name, .. } if name == "as_bytes" => as_bytes(on),
        _ => bytes,
    }
}

/// The bytes of a text, which does not have to be looked at as `&str` before.
fn as_bytes(text: &Expr) -> Expr {
    let of = match text {
        Expr::Method { on, name, .. } if name == "as_str" => on,
        text => text,
    };
    of.clone().method("as_bytes", vec![])
}

/// Whether Rust copies such a value by itself.
fn is_small(shape: &Shape) -> bool {
    matches!(shape, Shape::Bool | Shape::Float | Shape::Int(_))
}

/// The types behind a name, or nothing where Rust finds out all of them.
fn in_brackets(types: &[Option<Type>]) -> String {
    if types.is_empty() {
        return String::new();
    }
    let types: Vec<String> = types
        .iter()
        .map(|ty| ty.as_ref().map_or("_".to_owned(), crate::lower::types::handed_over))
        .collect();
    format!("::<{}>", types.join(", "))
}
