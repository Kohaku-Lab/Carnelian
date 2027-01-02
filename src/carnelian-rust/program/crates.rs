//! What a program does with Rust crates.

use crate::contracts::{of_crate, Contract, Gives, Moves, Use};
use crate::imports::{Receiver, Shape};
use crate::program::{Expr, ExprKind, VarId};
use crate::source::Span;
use crate::types::Type;

/// A call of a function or a method of a crate.
#[derive(Clone, Debug)]
pub struct RustCall {
    pub is_async: bool,
    pub must_use: Option<String>,
    /// Whether it never comes back.
    pub exits: bool,
    pub name: RustName,
    /// What a method is called on.
    pub of: Option<Expr>,
    /// What the signature asks of the receiver, before any conversions.
    pub receiver: Option<Receiver>,
    pub args: Vec<Expr>,
    /// What Rust wants for each argument.
    pub takes: Vec<Shape>,
    pub gives: Shape,
    /// Whether it may give an error instead.
    pub raises: bool,
    /// The types that nothing but the program says. `None` is for one that Rust finds out.
    pub types: Vec<Option<Type>>,
    /// The inputs borrowed by the result, counting the receiver first.
    pub borrows: Vec<usize>,
    /// The variables that the result looks into.
    pub looks_into: Vec<VarId>,
    /// The expression that would have to outlive this statement if the result were kept.
    pub temporary: Option<Span>,
}

impl RustCall {
    /// Whether the callback at this argument position can outlive the call, counting the receiver.
    pub fn keeps_callback(&self, at: usize) -> bool {
        let Some(i) = at.checked_sub(usize::from(self.of.is_some())) else { return false };
        matches!(self.takes.get(i), Some(Shape::Function(one)) if one.bounds.is_static)
    }

    /// What the operation needs from each slot, including any loans that survive the call.
    pub fn contract(&self) -> Contract {
        let mut contract =
            of_crate(self.receiver, &self.takes, &self.gives, self.raises, &self.borrows);
        if contract.gives == Gives::Pointer && self.builds_data() {
            contract.gives = Gives::New;
        }
        if self.drops_resource() {
            contract.uses = vec![Use::Take];
            contract.moves = Moves::All;
        }
        contract
    }

    /// The index of a window size that must remain positive at runtime.
    pub fn positive_window(&self) -> Option<usize> {
        let RustName::OfTrait(path, method) = &self.name else { return None };
        let stream =
            matches!(path.as_str(), "futures_util::StreamExt" | "futures_util::stream::StreamExt");
        (stream && method == "buffered" && self.of.is_some() && self.args.len() == 1).then_some(1)
    }

    /// Socket operations whose successful values have no reference to the listener.
    pub fn independent_result(&self) -> bool {
        let RustName::Method(method) = &self.name else { return false };
        let Some(of) = self.of.as_ref().and_then(|value| value.ty.foreign()) else { return false };
        of.path == "tokio::net::TcpListener"
            && matches!(method.as_str(), "accept" | "local_addr")
            && self.args.is_empty()
            && self.borrows.is_empty()
            && self.looks_into.is_empty()
    }

    /// A read or write that retains no link between the stream and its byte storage.
    pub fn transient_io(&self) -> bool {
        let RustName::OfTrait(path, method) = &self.name else { return false };
        self.borrows.is_empty()
            && matches!(
                (path.as_str(), method.as_str(), self.takes.as_slice()),
                ("tokio::io::AsyncReadExt", "read" | "read_exact", [Shape::MutBytes])
                    | ("tokio::io::AsyncReadExt", "read_buf", [Shape::OpenMut(_)])
                    | ("tokio::io::AsyncWriteExt", "write" | "write_all", [Shape::Bytes])
            )
    }

    /// Explicit destruction of a non-copyable Rust value.
    pub fn drops_resource(&self) -> bool {
        matches!(&self.name, RustName::Path(path) if path == "std::mem::drop")
            && self.args.first().and_then(|arg| arg.ty.foreign()).is_some_and(|ty| !ty.is_copy)
    }

    /// An atomic ordering argument and the choices disallowed for this operation.
    pub fn ordering(&self) -> Option<(usize, &'static [&'static str])> {
        let at = self
            .takes
            .iter()
            .rposition(|s| matches!(s, Shape::Type(p, _) if p == "std::sync::atomic::Ordering"))?;
        let name = self.atomic_method()?;

        let invalid: &[&str] = match name {
            "load" | "update" | "try_update" | "compare_exchange" | "compare_exchange_weak" => {
                &["Release", "AcqRel"]
            }
            "store" => &["Acquire", "AcqRel"],
            "fence" | "compiler_fence" => &["Relaxed"],
            _ => return None,
        };
        Some((at, invalid))
    }

    /// Standard atomic operations that may write through `&self`, including through an Arc.
    pub fn writes_atomic(&self) -> bool {
        self.atomic_method().is_some_and(|method| {
            method.starts_with("fetch_")
                || matches!(
                    method,
                    "swap"
                        | "store"
                        | "compare_exchange"
                        | "compare_exchange_weak"
                        | "update"
                        | "try_update"
                )
        })
    }

    /// The action on an atomic, directly or through a shared pointer.
    fn atomic_method(&self) -> Option<&str> {
        match &self.name {
            RustName::Path(path) => path.strip_prefix("std::sync::atomic::"),
            RustName::Method(method) => {
                let owner = self.of.as_ref()?.ty.foreign()?;
                owner.path.starts_with("std::sync::atomic::Atomic").then_some(method)
            }
            RustName::OfType(path, _, method) if path.starts_with("std::sync::atomic::Atomic") => {
                Some(method)
            }
            _ => None,
        }
    }

    /// The ordering given directly by name rather than computed at run time.
    pub fn named_order(&self, at: usize) -> Option<&str> {
        let mut value = self.args.get(at)?;
        while let ExprKind::Give(v) | ExprKind::Own(v) | ExprKind::Lend(v) = &value.kind {
            value = v;
        }
        match &value.kind {
            ExprKind::Variant { name, .. } => Some(name),
            ExprKind::Rust(call) => match &call.name {
                RustName::Constant(path) => path.strip_prefix("std::sync::atomic::Ordering::"),
                _ => None,
            },
            _ => None,
        }
    }

    /// A trait implemented by a class runs on its handle.
    pub fn uses_handle(&self) -> bool {
        matches!(self.name, RustName::OfTrait(..))
            && self.of.as_ref().is_some_and(|of| matches!(of.ty, Type::Class(..)))
    }

    /// A derived constructor gives class data, not a handle passed into the call.
    fn builds_data(&self) -> bool {
        if matches!(&self.name, RustName::Associated(Type::Class(..), ..)) {
            return true;
        }

        let data = self
            .types
            .iter()
            .flatten()
            .any(|ty| matches!(ty, Type::Class(..) | Type::Dict(..) | Type::Set(_)));
        data && !self.takes.iter().any(|ty| ty.has(&|part| part == &self.gives))
    }

    /// Whether the result is itself a reference rather than an object containing references.
    pub fn lends_reference(&self) -> bool {
        matches!(
            self.gives,
            Shape::TypeRef(..) | Shape::Seen(_) | Shape::Text | Shape::Bytes | Shape::Items(_)
        )
    }

    /// Whether this result lends a collection or an object from an existing loan.
    pub fn lends_items(&self) -> bool {
        if self.looks_into.is_empty() || self.raises {
            return false;
        }
        match &self.gives {
            Shape::Maybe(one) => match &**one {
                Shape::Seen(inside) => matches!(**inside, Shape::List(_) | Shape::Type(..)),
                Shape::TypeRef(..) => true,
                _ => false,
            },
            Shape::Items(_) => true,
            _ => false,
        }
    }

    /// Whether it gives a part of what it is called on, to be changed on the same line.
    pub fn gives_part(&self) -> bool {
        self.gives.is_part()
    }

    /// How a program calls it.
    pub fn written(&self) -> &str {
        match &self.name {
            RustName::Path(name)
            | RustName::Handler(name, _)
            | RustName::Tuple(name)
            | RustName::Constant(name)
            | RustName::OfType(_, _, name)
            | RustName::Associated(_, _, name) => name,
            RustName::Method(name) | RustName::OfTrait(_, name) | RustName::Field(name) => name,
            RustName::OfFile(_) => "",
            RustName::Range => "range",
            RustName::Future => "await",
        }
    }
}

/// How Rust names what is called.
#[derive(Clone, Debug)]
pub enum RustName {
    /// A named Future awaited directly rather than produced by a call.
    Future,
    /// A half-open range supplied to a Rust parameter.
    Range,
    /// The path of a function.
    Path(String),
    /// A function that takes a named async handler as a function item.
    Handler(String, String),
    /// A tuple struct constructor whose arguments become its fields.
    Tuple(String),
    /// The path of an associated constant.
    Constant(String),
    /// A function of a type. An explicit empty list selects the type's defaults.
    OfType(String, Option<Vec<Type>>, String),
    /// An associated function called through its trait.
    Associated(Type, String, String),
    /// A method of the value itself.
    Method(String),
    /// A field of the value, which is only read.
    Field(String),
    /// A method that the value has by the trait at this path.
    OfTrait(String, String),
    /// What the language itself does with files and other things that end.
    OfFile(FileCall),
}

/// What happens to a file, or to something else that a `with` holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileCall {
    /// Opens one to read it.
    Open,
    /// Opens a new one to write it.
    Create,
    /// Opens one to write behind what is there.
    Append,
    /// Gives the rest of the text.
    Read,
    /// Gives line after line.
    Lines,
    /// Writes a text.
    Write,
    /// Writes what is still waiting, and closes it.
    Close,
    /// Ends something that has nothing to write.
    Drop,
}

impl RustCall {
    /// A concrete Rust input that needs the object itself, not its shared handle.
    pub fn consumes_object(&self, at: usize, input: &Expr) -> bool {
        let Type::Rust(one) = input.ty.bare() else { return false };
        if !one.can_change || one.borrows || one.is_copy || !one.is_clone {
            return false;
        }
        let Some(index) = at.checked_sub(usize::from(self.of.is_some())) else {
            return self.receiver == Some(Receiver::UsesUp);
        };
        match self.takes.get(index) {
            Some(Shape::Type(..)) => true,
            Some(Shape::Maybe(inside)) => matches!(**inside, Shape::Type(..)),
            _ => false,
        }
    }

    /// The values that it gets.
    pub fn values(&self) -> Vec<&Expr> {
        self.of.iter().chain(&self.args).collect()
    }
}
