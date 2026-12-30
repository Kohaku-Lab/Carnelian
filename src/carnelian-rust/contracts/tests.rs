//! Tests that the tables leave nothing out.

use std::collections::BTreeMap;

use crate::contracts::{of_method, settle, Effects, Use};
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
fn effects_cross_files_and_cycles_but_never_go_back_to_a_callee() {
    let a = Effects { looks: vec![Type::Str, Type::Str], ..Effects::default() };
    let b = Effects { changes: vec![Type::Str], ..Effects::default() };
    let c = Effects { drops: vec![Type::Bytes], ..Effects::default() };
    let found = settle(BTreeMap::from([
        ("start".into(), (Effects::default(), vec!["a".into(), "rust".into()])),
        ("a".into(), (a, vec!["b.read".into(), "b.read".into()])),
        ("b.read".into(), (b, vec!["a".into(), "end".into()])),
        ("end".into(), (c.clone(), vec!["end".into()])),
    ]));

    assert_eq!(found.len(), 4);
    assert_eq!(found["end"], c);
    let mut common = Effects {
        looks: vec![Type::Str],
        changes: vec![Type::Str],
        drops: vec![Type::Bytes],
        unseen: false,
    };
    assert_eq!(found["a"], common);
    assert_eq!(found["b.read"], common);
    common.unseen = true;
    assert_eq!(found["start"], common);
}

#[test]
fn an_unknown_call_alone_can_change_a_summary() {
    let found = settle(BTreeMap::from([
        ("x".into(), (Effects::default(), vec!["y".into()])),
        ("y".into(), (Effects::default(), vec!["x".into(), "missing".into()])),
        ("pure".into(), (Effects::default(), Vec::new())),
    ]));

    let mut effects = Effects::default();
    assert_eq!(found["pure"], effects);
    assert!(effects.joins(&found["x"]));
    assert!(effects.unseen);
    assert!(!effects.joins(&found["y"]));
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
