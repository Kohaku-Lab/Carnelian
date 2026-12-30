//! Tests that the tables leave nothing out.

use crate::contracts::{of_method, Use};
use crate::types::builtins::Method;
use crate::types::Type;

/// Every type of the language that has methods.
fn types() -> Vec<Type> {
    let text = || Box::new(Type::Str);
    let pair = Type::Tuple(vec![Type::Int, Type::Int]);
    let (list, set) = (Type::List(text()), Type::Set(text()));
    let dict = Type::Dict(text(), Box::new(Type::Int));
    vec![list, set, dict, Type::Str, Type::Bytes, Type::Int, Type::Float, pair]
}

#[test]
fn every_method_has_a_row() {
    let mut missing = Vec::new();
    for ty in types() {
        for (name, method) in Method::of(&ty) {
            if of_method(*method, &ty, 0).is_none() {
                missing.push(format!("{ty}.{name}"));
            }
        }
    }
    assert!(missing.is_empty(), "no contract for {missing:?}");
}

#[test]
fn the_table_agrees_with_check_on_what_changes() {
    for ty in types() {
        for (name, method) in Method::of(&ty) {
            let Some(row) = of_method(*method, &ty, 0) else { continue };
            let changes = row.use_of(0) == Use::Change;
            assert_eq!(changes, method.changes(), "{ty}.{name}");
        }
    }
}
