//! What a program does with Rust crates.

use crate::contracts::{of_crate, Contract, Gives};
use crate::imports::{Receiver, Shape};
use crate::program::{Expr, VarId};
use crate::source::Span;
use crate::types::Type;

/// A call of a function or a method of a crate.
#[derive(Clone, Debug)]
pub struct RustCall {
    pub is_async: bool,
    pub must_use: Option<String>,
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
    /// What the operation needs from each slot, including any loans that survive the call.
    pub fn contract(&self) -> Contract {
        let mut contract =
            of_crate(self.receiver, &self.takes, &self.gives, self.raises, &self.borrows);
        if contract.gives == Gives::Pointer && self.builds_data() {
            contract.gives = Gives::New;
        }
        contract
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
            | RustName::Tuple(name)
            | RustName::Constant(name)
            | RustName::OfType(_, _, name)
            | RustName::Associated(_, _, name) => name,
            RustName::Method(name) | RustName::OfTrait(_, name) | RustName::Field(name) => name,
            RustName::OfFile(_) => "",
            RustName::Range => "range",
        }
    }
}

/// How Rust names what is called.
#[derive(Clone, Debug)]
pub enum RustName {
    /// A half-open range supplied to a Rust parameter.
    Range,
    /// The path of a function.
    Path(String),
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
    /// The values that it gets.
    pub fn values(&self) -> Vec<&Expr> {
        self.of.iter().chain(&self.args).collect()
    }
}
