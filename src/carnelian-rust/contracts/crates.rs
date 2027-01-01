//! What a Rust signature takes, returns and borrows, and the conversions on either side of the call.

use crate::contracts::{Contract, Gives, Moves, Runs, Use};
use crate::imports::{Closure, Receiver, Shape};

/// A checked crate call. `takes` excludes the receiver; `lends` numbers all inputs from zero,
/// starting with the receiver when there is one. An open field keeps the object itself.
pub fn of_crate(
    receiver: Option<Receiver>,
    takes: &[Shape],
    gives: &Shape,
    raises: bool,
    lends: &[usize],
) -> Contract {
    let first = receiver.map(|one| match one {
        Receiver::Looks => Use::Look,
        Receiver::Changes => Use::Change,
        Receiver::UsesUp => Use::Take,
    });
    let uses: Vec<_> = first.into_iter().chain(takes.iter().map(crate_use)).collect();
    let moves = match uses.first() {
        Some(Use::Change | Use::Take) => Moves::All,
        _ => Moves::Nothing,
    };

    let fails = raises || matches!(gives, Shape::Fallible(..));
    let gives = match result(gives, lends) {
        Gives::New if uses.contains(&Use::Keep) => Gives::Shared,
        other => other,
    };

    Contract {
        shares: false,
        uses,
        moves,
        gives,
        borrows: lends.to_vec(),
        runs: if takes.iter().any(runs_code) { &[Runs::Calls] } else { &[] },
        fails,
        rust: "{crate}",
    }
}

/// A callback may be inside an option, a tuple or a type parameter.
fn runs_code(shape: &Shape) -> bool {
    match shape {
        Shape::Function(_) | Shape::Iterator(_) => true,
        Shape::Tuple(parts)
        | Shape::Type(_, parts)
        | Shape::TypeRef(_, parts)
        | Shape::TypeMut(_, parts) => parts.iter().any(runs_code),

        Shape::Items(one)
        | Shape::List(one)
        | Shape::Maybe(one)
        | Shape::Seen(one)
        | Shape::Fallible(one, _) => runs_code(one),
        _ => false,
    }
}

/// A tuple is given at once. A part that must move requires the whole tuple to move.
pub fn crate_use(shape: &Shape) -> Use {
    match shape {
        Shape::TypeMut(..) | Shape::MutBytes | Shape::OpenMut(_) => Use::Change,
        Shape::Type(..) | Shape::Iterator(_) => Use::Take,
        Shape::Open(_) => Use::Keep,
        Shape::Function(one) if one.bounds.is_static => Use::Keep,
        Shape::Maybe(one) | Shape::Fallible(one, _) => crate_use(one),
        Shape::Tuple(parts) => parts.iter().map(crate_use).fold(Use::Look, together),
        _ => Use::Look,
    }
}

/// The use that covers both parts of an argument.
fn together(left: Use, right: Use) -> Use {
    match (left, right) {
        (Use::Take, _) | (_, Use::Take) => Use::Take,
        (Use::Keep, Use::Change) | (Use::Change, Use::Keep) => Use::Take,
        (Use::Keep, _) | (_, Use::Keep) => Use::Keep,
        (Use::Change, _) | (_, Use::Change) => Use::Change,
        _ => Use::Look,
    }
}

/// What the successful result denotes. A new iterator can itself borrow several arguments.
fn result(shape: &Shape, lends: &[usize]) -> Gives {
    match shape {
        Shape::Nothing => Gives::Nothing,
        Shape::Maybe(one) if **one == Shape::Nothing => Gives::Value,
        Shape::Maybe(one) | Shape::Fallible(one, _) => result(one, lends),
        Shape::Seen(one) if matches!(**one, Shape::OwnText | Shape::OwnBytes) => piece(lends),
        Shape::Text | Shape::Bytes => piece(lends),

        Shape::TypeRef(..)
        | Shape::TypeMut(..)
        | Shape::OpenRef(_)
        | Shape::Seen(_)
        | Shape::Items(_) => match lends {
            [at] => Gives::Part(*at),
            [] => Gives::Shared,
            _ => Gives::OneOf,
        },

        Shape::Type(..) | Shape::List(_) | Shape::Iterator(_) | Shape::Path => Gives::New,
        Shape::Open(_) => Gives::Pointer,
        Shape::Function(_) => Gives::Shared,
        _ => Gives::Value,
    }
}

/// A stretch of text or bytes, possibly from several inputs.
fn piece(lends: &[usize]) -> Gives {
    match lends {
        [at] => Gives::Piece(*at),
        [] => Gives::Value,
        _ => Gives::OneOf,
    }
}

/// A conversion at one level. Children use the same direction, except that a callback's arguments
/// travel in the opposite direction from the callback itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conversion<'a> {
    /// A template on the prepared argument or successful result, named `{0}`.
    Rust(&'static str),
    /// `crn::fit::<T>({0}, {line})` for the exact integer type required by Rust.
    Fit(&'a str),
    /// The one character of a checked text literal.
    Character,
    /// A checked byte literal of this length, as an array or a reference to it.
    Array { len: usize, borrowed: bool },
    /// A reference to the exact Rust type, not a slice of it.
    Reference(&'a Shape),
    /// A borrowed slice and the conversion to apply when reading each element.
    Slice { item: &'a Shape, rust: &'static str },
    /// A new vector with the converted elements.
    Vector(&'a Shape),
    /// Convert the payload only when present.
    Optional(&'a Shape),
    /// Take the tuple apart once and convert each component.
    Tuple(&'a [Shape]),
    /// A closure with the crate's parameters, result, bounds and possible error.
    Callback(&'a Closure),
    /// Convert each item when requested, not when making the iterator.
    Iterator(&'a Shape),
    /// The successful item of a fallible iterator and the path of its error.
    Fallible(&'a Shape, &'a str),
}

/// The argument of a crate, after it is held as the signature requires.
pub fn to_rust(shape: &Shape) -> Conversion<'_> {
    conversions(shape).0
}

/// The success value of a crate before it goes to its home.
pub fn from_rust(shape: &Shape) -> Conversion<'_> {
    conversions(shape).1
}

/// The rules in both directions, to Rust first. No child is converted until it is needed.
fn conversions(shape: &Shape) -> (Conversion<'_>, Conversion<'_>) {
    use Conversion::Rust;
    let same = Rust("{0}");
    let both = |one| (one, one);
    match shape {
        Shape::Nothing | Shape::Bool | Shape::Float | Shape::Text | Shape::Bytes => both(same),
        Shape::SmallFloat => (Rust("{0} as f32"), Rust("f64::from({0})")),
        Shape::Int(size) => integers(size),
        Shape::Char => (Conversion::Character, Rust("String::from({0})")),
        Shape::Array { len, borrowed } => {
            (Conversion::Array { len: *len, borrowed: *borrowed }, Rust("{0}.to_vec()"))
        }

        Shape::OwnText => (Rust("{0}.to_owned()"), same),
        Shape::TextMap => {
            let map = "{0}.iter().map(|(k, v)| (k.clone(), v.clone())).collect::<std::collections::BTreeMap<_, _>>()";
            (Rust(map), same)
        }
        Shape::OwnBytes => (Rust("{0}.to_vec()"), same),
        Shape::EitherText | Shape::EitherBytes => {
            (Rust("std::borrow::Cow::Borrowed({0})"), Rust("{0}.into_owned()"))
        }
        Shape::Buffer => (Rust("{0}.to_vec().into()"), Rust("Vec::<u8>::from({0})")),
        Shape::Path => (Rust("std::path::Path::new({0})"), Rust("{0}.to_path_buf()")),
        Shape::Seen(inner) => (Conversion::Reference(inner), reference(inner)),

        Shape::Type(..) | Shape::TypeRef(..) | Shape::TypeMut(..) => both(same),
        Shape::Open(_) | Shape::OpenRef(_) | Shape::Handler(..) | Shape::OpenMut(_) => both(same),
        Shape::MutBytes => (Rust("&mut ({0})[..]"), same),
        Shape::Items(item) => both(Conversion::Slice { item, rust: "{0}" }),
        Shape::List(inner) => both(Conversion::Vector(inner)),
        Shape::Maybe(inner) => both(Conversion::Optional(inner)),
        Shape::Tuple(parts) => both(Conversion::Tuple(parts)),
        Shape::Function(one) => both(Conversion::Callback(one)),
        Shape::Iterator(item) => both(Conversion::Iterator(item)),
        Shape::Fallible(item, error) => both(Conversion::Fallible(item, error)),
    }
}

/// Wide and unsigned results must fit the language's signed integer.
fn integers(size: &str) -> (Conversion<'_>, Conversion<'_>) {
    use Conversion::Rust;
    let from = match size {
        "i64" => return (Rust("{0}"), Rust("{0}")),
        "i8" | "u8" | "i16" | "u16" | "i32" | "u32" => Rust("i64::from({0})"),
        _ => Rust("crn::count({0}, {line})"),
    };
    (Conversion::Fit(size), from)
}

/// References to strings and vectors give slices without copying their contents.
fn reference(inner: &Shape) -> Conversion<'_> {
    match inner {
        Shape::OwnText => Conversion::Rust("{0}.as_str()"),
        Shape::OwnBytes => Conversion::Rust("{0}.as_slice()"),
        Shape::List(item) => Conversion::Slice { item, rust: "{0}.as_slice()" },
        other => Conversion::Reference(other),
    }
}
