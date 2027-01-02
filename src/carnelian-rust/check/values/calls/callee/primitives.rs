//! Calls on fixed-width numbers, using the signatures of Rust's numeric primitives.

use crate::check::checker::Checker;
use crate::check::crates::Written;
use crate::check::near::bare_builtin;
use crate::diagnostics::Kind;
use crate::imports::{primitive, Primitive, Shape};
use crate::program::{Expr, ExprKind, RustCall, RustName};
use crate::syntax::{tree, write_value};
use crate::types::{Size, Type};

impl Checker {
    /// A function called on a width, unless the name belongs to the program.
    pub(in crate::check::values) fn numeric_function(
        &mut self,
        word: &str,
        name: &tree::Name,
        call: Written,
    ) -> Option<(ExprKind, Type)> {
        let bare = bare_builtin(word);
        let width = Size::named(bare)?;
        if bare == word
            && (self.names.contains_key(word)
                || self.taken.contains_key(word)
                || self.heads.contains_key(&self.full(word)))
        {
            return None;
        }
        let sig = match primitive(bare, &name.text, &self.pointer_bytes)? {
            Ok(sig) => sig,
            Err(why) => return Some(self.no_width(call, why)),
        };
        Some(self.primitive_call(width, None, name, call, sig))
    }

    /// A number keeps its declared width when used as a receiver.
    pub(in crate::check::values) fn numeric_method(
        &mut self,
        of: &Expr,
        written: &str,
        name: &tree::Name,
        call: Written,
    ) -> Option<(ExprKind, Type)> {
        let receiver = match &of.kind {
            ExprKind::Widened(inner) => inner.as_ref(),
            _ => of,
        };
        let width = match receiver.ty {
            Type::Sized(size) => size,
            Type::Int => Size::I64,
            Type::Float => Size::F64,
            _ => return None,
        };
        let sig = match primitive(width.name(), &name.text, &self.pointer_bytes)? {
            Ok(sig) => sig,
            Err(why) => return Some(self.no_width(call, why)),
        };

        if sig.method && !matches!(receiver.ty, Type::Sized(_)) {
            let why = format!("`{}` needs a number with an explicit width", name.text);
            let args = call.args.iter().map(|a| write_value(&a.value)).collect::<Vec<_>>();
            let fix = format!("{}({written}).{}({})", width.name(), name.text, args.join(", "));
            self.wrong_type(name.span, why, "choose a width", fix);
            return Some(self.not_called(call.args));
        }
        Some(self.primitive_call(width, Some(receiver.clone()), name, call, sig))
    }

    /// A target that provides no width cannot be used for a native byte conversion.
    fn no_width(&mut self, call: Written, why: String) -> (ExprKind, Type) {
        self.wrong(Kind::Type, call.call.span, format!("cannot tell the size of usize: {why}"));
        self.not_called(call.args)
    }

    /// Rust's inherent function syntax accepts the receiver as the first operand.
    fn primitive_call(
        &mut self,
        width: Size,
        receiver: Option<Expr>,
        name: &tree::Name,
        call: Written,
        mut sig: Primitive,
    ) -> (ExprKind, Type) {
        let owner = width.name();
        let function = format!("{owner}::{}", name.text);
        if sig.method != receiver.is_some() {
            let target = if sig.method { "a value" } else { "the type" };
            let why = format!("call `{}` on {target}, not here", name.text);
            let at = if sig.method { format!("{owner}(x)") } else { owner.to_owned() };
            let args = call.args.iter().map(|a| write_value(&a.value)).collect::<Vec<_>>();
            let write = format!("{at}.{}({})", name.text, args.join(", "));
            self.wrong_type(name.span, why, "write", write);
            return self.not_called(call.args);
        }

        let count = sig.takes.len();
        if call.brackets.is_some() || call.args.len() != count {
            let why =
                format!("`{function}` takes {count} positional arguments and no type parameters");
            self.wrong(Kind::Type, call.call.span, why);
            return self.not_called(call.args);
        }
        if self.has_keyword(&name.text, call.args) {
            return self.not_called(call.args);
        }

        let mut args = Vec::new();
        if let Some(of) = receiver {
            args.push(of);
            sig.takes.insert(0, number_shape(width));
        }

        for (arg, shape) in call.args.iter().zip(&sig.takes[args.len()..]) {
            let ty = stored(shape);
            let why = |other: &Type| format!("`{function}` takes {ty} here, not {other}");
            let value = self.expected(&arg.value, &ty, why);
            self.literal_width(&value, shape);
            args.push(value);
        }
        rust_call(function, args, sig)
    }
}

/// A normal Rust call, retaining the numeric result's declared width.
fn rust_call(path: String, args: Vec<Expr>, sig: Primitive) -> (ExprKind, Type) {
    let ty = stored(&sig.gives);
    let call = RustCall {
        name: RustName::Path(path),
        receiver: None,
        of: None,
        args,
        takes: sig.takes,
        gives: sig.gives,
        raises: false,

        types: vec![],
        borrows: vec![],
        looks_into: vec![],
        temporary: None,
        is_async: false,
        must_use: None,
        exits: false,
    };
    (ExprKind::Rust(Box::new(call)), ty)
}

/// The corresponding Rust parameter.
fn number_shape(width: Size) -> Shape {
    match width {
        Size::F32 => Shape::SmallFloat,
        Size::F64 => Shape::Float,
        _ => Shape::Int(width.name().to_owned()),
    }
}

/// The storable types in the checked primitive signature table.
fn stored(shape: &Shape) -> Type {
    match shape {
        Shape::Int(name) => Type::Sized(Size::named(name).expect("numeric width")),
        Shape::Float => Type::Sized(Size::F64),
        Shape::SmallFloat => Type::Sized(Size::F32),
        Shape::Bool => Type::Bool,
        Shape::Array { .. } => Type::Bytes,
        Shape::Maybe(item) => stored(item).or_none(),
        Shape::Tuple(parts) => Type::Tuple(parts.iter().map(stored).collect()),
        _ => unreachable!("the primitive table contains only scalar and byte signatures"),
    }
}
