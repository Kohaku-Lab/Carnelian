//! Short ways to make a value of others.

use crate::form::rust::{Expr, Sign, Stmt};
use crate::program::Comparison;

/// Before the name of a method that is not the one of Rust with that name. It is not printed.
const OWN: &str = "own ";

/// The methods of Rust that say nothing about what a program does.
const SAME_NAMES: [&str; 10] = [
    "as_ref",
    "as_slice",
    "as_str",
    "borrow",
    "clone",
    "len",
    "read_cell",
    "to_owned",
    "to_string",
    "to_vec",
];

/// The name of a method as it stands in Rust.
pub fn printed(name: &str) -> &str {
    name.strip_prefix(OWN).unwrap_or(name)
}

impl Expr {
    /// Lines, and the value that they are for.
    pub fn block(body: Vec<Stmt>, value: Expr) -> Expr {
        Expr::Block { body, value: Box::new(value), at: None }
    }

    /// Awaits the call while all temporary arguments are still in scope.
    pub fn awaited(self) -> Expr {
        match self {
            Expr::Block { body, value, at } => {
                Expr::Block { body, value: Box::new(value.awaited()), at }
            }
            value => Expr::Await(Box::new(value)),
        }
    }

    /// Whether this is the variable or the field `place`.
    pub fn is_the_place(&self, place: &Expr) -> bool {
        match (self, place) {
            (Expr::Name(one), Expr::Name(other)) => one == other,
            (Expr::Deref(one), Expr::Deref(other)) => one.is_the_place(other),
            (Expr::Field { of: one, name }, Expr::Field { of: other, name: same }) => {
                name == same && one.is_the_place(other)
            }
            _ => false,
        }
    }

    /// A method of the program, which may have the name of one that only looks at a value.
    pub fn own_method(self, name: &str, args: Vec<Expr>) -> Expr {
        if SAME_NAMES.contains(&name) {
            self.method(&format!("{OWN}{name}"), args)
        } else {
            self.method(name, args)
        }
    }

    /// `&self`.
    pub fn borrow(self) -> Expr {
        Expr::Borrow(Box::new(self))
    }

    /// `[a, b]` for `vec![a, b]`, for something that is only gone through.
    pub fn as_array(self) -> Expr {
        match self {
            Expr::Items(items) => Expr::Array(items),
            other => other,
        }
    }

    /// The same as a slice: `&[items]` in place of `&vec![items]`.
    pub fn as_slice(self) -> Expr {
        match self {
            Expr::Borrow(inner) => match *inner {
                Expr::Items(items) => Expr::Array(items).borrow(),
                other => other.borrow(),
            },
            other => other,
        }
    }

    /// `self.to_owned()`, or `String::new()` for `""`.
    pub fn to_text(self) -> Expr {
        match self {
            Expr::Text(text) if text.is_empty() => {
                Expr::Call { function: "String::new".to_owned(), args: vec![] }
            }
            text => text.method("to_owned", vec![]),
        }
    }

    /// The text of a value that shows itself without a function of the program.
    pub fn said(self) -> Expr {
        Expr::Format { prints: false, template: "{}".to_owned(), args: vec![self] }
    }

    /// `left sign right`.
    pub fn binary(left: Expr, sign: Sign, right: Expr) -> Expr {
        Expr::Binary { sign, left: Box::new(left), right: Box::new(right) }
    }

    /// The name of something.
    pub fn name(name: &str) -> Expr {
        Expr::Name(name.to_owned())
    }

    /// `*self`.
    pub fn deref(self) -> Expr {
        Expr::Deref(Box::new(self))
    }

    /// `self as ty`.
    pub fn cast(self, ty: &'static str) -> Expr {
        Expr::Cast { value: Box::new(self), ty }
    }

    /// `function(arg)`.
    pub fn call(function: &str, arg: Expr) -> Expr {
        Expr::Call { function: function.to_owned(), args: vec![arg] }
    }

    /// Whether it is a name or a field of one, which costs nothing to find.
    pub fn is_simple(&self) -> bool {
        match self {
            Expr::Name(_) => true,
            Expr::Field { of, .. } => of.is_simple(),
            _ => false,
        }
    }

    /// `!self`, in the shortest way to say it.
    pub fn turned(self) -> Expr {
        match self {
            Expr::Not(inner) => *inner,
            Expr::Binary { sign: Sign::Comparison(Comparison::Equal), left, right } => {
                Expr::Binary { sign: Sign::Comparison(Comparison::Differs), left, right }
            }
            Expr::Binary { sign: Sign::Comparison(Comparison::Differs), left, right } => {
                Expr::Binary { sign: Sign::Comparison(Comparison::Equal), left, right }
            }
            other => Expr::Not(Box::new(other)),
        }
    }

    /// A place for a method whose receiver takes a reference automatically.
    pub fn receiver(self) -> Self {
        match self {
            Expr::Borrow(value) | Expr::BorrowMut(value) => *value,
            value => value,
        }
    }

    /// `self.name(args)`. A dot goes through a constant that is made late by itself.
    pub fn method(self, name: &str, args: Vec<Expr>) -> Expr {
        let on = match self {
            Expr::Deref(inner) if inner.is_constant() || inner.is_borrowed() => inner,
            on => Box::new(on),
        };
        Expr::Method { on, name: name.to_owned(), args }
    }

    /// Whether it is what a pointer gives to look into what it points to.
    fn is_borrowed(&self) -> bool {
        match self {
            Expr::Method { name, args, .. } => {
                args.is_empty() && matches!(name.as_str(), "borrow" | "borrow_mut")
            }
            _ => false,
        }
    }

    /// Whether it is the name of a constant, which has capital letters.
    fn is_constant(&self) -> bool {
        match self {
            Expr::Name(name) => {
                !name.rsplit("::").next().unwrap_or(name).contains(char::is_lowercase)
            }
            _ => false,
        }
    }
}
