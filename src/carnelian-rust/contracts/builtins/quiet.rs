//! What the Rust of the rows calls, by whether that changes anything.

use std::collections::HashSet;
use std::sync::LazyLock;

use crate::contracts::builtins::{of_function, of_method, of_operator};
use crate::contracts::contract::{Contract, Use};
use crate::syntax::tree::Op;
use crate::types::builtins::{Function, Method};
use crate::types::Type;

/// Everything that only rows call which change nothing, cannot give an error, and run no method of a class.
static QUIET: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    let is_quiet = |row: &Contract| {
        !row.fails
            && row.runs.is_empty()
            && !row.uses.iter().any(|one| matches!(one, Use::Change | Use::Take))
    };
    let (quiet, loud): (Vec<_>, Vec<_>) = rows().into_iter().partition(is_quiet);

    let named = |rows: Vec<Contract>| rows.into_iter().flat_map(|row| called(row.rust));
    let loud: HashSet<_> = named(loud).collect();
    named(quiet).filter(|name| !loud.contains(name)).collect()
});

/// Whether Rust with this name, such as `crn::title` or `to_lowercase`, comes from a row that changes nothing.
pub fn is_quiet(name: &str) -> bool {
    QUIET.contains(name)
}

/// The names that Rust calls, each with the path before it.
pub fn called(rust: &str) -> impl Iterator<Item = &str> {
    let is_in = |one: char| one.is_alphanumeric() || one == '_' || one == ':';
    let names = rust.match_indices('(').map(move |(at, _)| {
        let from = rust[..at]
            .rfind(|one| !is_in(one))
            .map_or(0, |end| end + rust[end..].chars().next().map_or(1, char::len_utf8));
        &rust[from..at]
    });
    names.filter(|name| !name.is_empty())
}

/// Every row that belongs to a method, a function or a sign, for types that have different ones.
fn rows() -> Vec<Contract> {
    let types = types();
    let methods = types.iter().flat_map(|ty| {
        let all = Method::of(ty).iter();
        all.flat_map(move |(_, one)| (0..4).filter_map(move |count| of_method(*one, ty, count)))
    });

    let functions = types.iter().flat_map(|ty| {
        let all = Function::ALL.iter();
        all.flat_map(move |(_, one)| {
            (0..4).map(move |count| of_function(*one, ty, count, &Type::None))
        })
    });

    let pairs = types.iter().flat_map(|left| types.iter().map(move |gives| (left, gives)));
    let signs = pairs.flat_map(|(left, gives)| {
        Op::ALL.iter().filter_map(move |op| of_operator(*op, left, gives))
    });
    methods.chain(functions).chain(signs).collect()
}

/// A type for each table.
fn types() -> Vec<Type> {
    let text = || Box::new(Type::Str);
    let pair = Type::Tuple(vec![Type::Int, Type::Int]);
    let numbers = [Type::Int, Type::Float].map(|one| Type::List(Box::new(one)));
    let (list, set) = (Type::List(text()), Type::Set(text()));
    let dict = Type::Dict(text(), Box::new(Type::Int));

    let mut all = vec![list, set, dict, pair, Type::Str, Type::Bytes, Type::BigInt];
    all.extend([Type::Int, Type::Float]);
    all.extend(numbers);
    all
}
