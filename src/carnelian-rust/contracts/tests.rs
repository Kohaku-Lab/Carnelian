//! Tests that the tables leave nothing out.

use std::collections::BTreeMap;

use crate::contracts::{
    changes, from_rust, of_crate, of_method, of_operator, settle, to_rust, Conversion, Effects,
    Gives, Moves, Runs, Use,
};
use crate::imports::{Bounds, Closure, Receiver, Shape};
use crate::syntax::tree::Op;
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
fn scalar_effects_cover_the_math_module_only_by_its_resolved_names() {
    let source = crate::stdlib::source("math").unwrap();
    let (module, wrong) = crate::syntax::parse(&source);
    assert!(wrong.is_empty());
    let names = module.items.iter().filter_map(|item| match item {
        crate::syntax::tree::Item::Function(f) => Some(f.name.text.as_str()),
        _ => None,
    });
    let mut actual: Vec<_> = names.collect();
    let mut expected = super::inferred::SCALAR_MATH.to_vec();
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected);

    for name in actual {
        assert!(Effects::arguments_only(&format!("__crn_std::math::{name}")));
        assert!(!Effects::arguments_only(name));
    }
    assert!(!Effects::arguments_only("__crn_std::math::unknown"));
    assert!(!Effects::arguments_only("other::math::hypot"));
}

#[test]
fn effects_cross_files_and_cycles_but_never_go_back_to_a_callee() {
    let a = Effects { looks: vec![Type::Str, Type::Str], ..Effects::default() };
    let b = Effects { changes: vec![Type::Str], ..Effects::default() };
    let c = Effects { looks: vec![Type::Bytes], ..Effects::default() };
    let found = settle(BTreeMap::from([
        ("start".into(), (Effects::default(), vec!["a".into(), "rust".into()])),
        ("a".into(), (a, vec!["b.read".into(), "b.read".into()])),
        ("b.read".into(), (b, vec!["a".into(), "end".into()])),
        ("end".into(), (c.clone(), vec!["end".into()])),
    ]));

    assert_eq!(found.len(), 4);
    assert_eq!(found["end"], c);
    let mut common =
        Effects { looks: vec![Type::Str, Type::Bytes], changes: vec![Type::Str], unseen: false };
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
fn the_table_says_which_methods_change_something() {
    let expected = [
        ("list", "append clear extend insert pop remove reverse sort"),
        ("dict", "clear pop popitem setdefault update"),
        (
            "set",
            concat!(
                "add clear difference_update discard intersection_update pop remove ",
                "symmetric_difference_update update"
            ),
        ),
    ];

    for ty in types() {
        let named = Method::of(&ty).iter().filter(|(_, method)| changes(*method, &ty));
        let mut found: Vec<&str> = named.map(|(name, _)| *name).collect();
        found.sort_unstable();

        let shown = ty.to_string();
        let row = expected.iter().find(|(kind, _)| shown.starts_with(kind));
        assert_eq!(found.join(" "), row.map_or("", |(_, all)| all), "{ty}");
    }
}

#[test]
fn what_a_method_puts_somewhere_is_kept_or_shared() {
    let list = Type::List(Box::new(Type::Int));
    let dict = Type::Dict(Box::new(Type::Str), Box::new(Type::Int));

    let row = of_method(Method::SetDefault, &dict, 2).unwrap();
    assert_eq!([row.use_of(1), row.use_of(2)], [Use::Keep, Use::Keep]);
    assert!(row.leaves_it());
    assert!(!of_method(Method::Pop, &dict, 1).unwrap().leaves_it());

    assert!(of_method(Method::Extend, &list, 1).unwrap().shares);
    assert!(of_method(Method::Copy, &list, 0).unwrap().shares);
    assert!(!of_method(Method::Append, &list, 1).unwrap().shares);

    let joined = of_operator(Op::Add, &list, &list).unwrap();
    assert_eq!(joined.use_of(0), Use::Reuse);
    assert!(joined.shares);
}

#[test]
fn a_method_can_return_something_from_either_input() {
    let receiver = Some(Receiver::Looks);
    let both = of_crate(receiver, &[Shape::Text], &Shape::Text, false, &[0, 1]);
    assert_eq!(both.borrows, [0, 1]);
    assert_eq!(both.gives, Gives::OneOf);
    assert_eq!(both.uses, [Use::Look, Use::Look]);

    let one = of_crate(receiver, &[Shape::Text], &Shape::Text, false, &[1]);
    assert_eq!(one.gives, Gives::Piece(1));
    let item = Shape::Maybe(Box::new(Shape::TypeRef("shop::Item".into(), vec![])));
    let found = of_crate(receiver, &[Shape::Text], &item, false, &[0]);
    assert_eq!(found.gives, Gives::Part(0));
    assert_eq!(found.borrows, [0]);
}

#[test]
fn data_moves_but_an_open_field_keeps_a_pointer() {
    let row = Shape::Type("shop::Row".into(), vec![]);
    let field = Shape::Open("T".into());
    let list = Shape::List(Box::new(row.clone()));
    let inputs = [row.clone(), field, list, Shape::OwnText, Shape::OwnBytes];
    let call = of_crate(Some(Receiver::Changes), &inputs, &Shape::Nothing, true, &[]);
    assert_eq!(call.uses, [Use::Change, Use::Take, Use::Keep, Use::Look, Use::Look, Use::Look]);
    assert_eq!(call.moves, Moves::All);
    assert_eq!(call.gives, Gives::Nothing);
    assert!(call.fails);

    let call = of_crate(Some(Receiver::UsesUp), &[], &row, false, &[]);
    assert_eq!(call.uses, [Use::Take]);
    assert_eq!(call.gives, Gives::New);
    assert!(call.borrows.is_empty());
    assert!(!call.fails);
}

#[test]
fn the_iterator_borrows_but_its_next_item_can_fail() {
    let row = Shape::Type("csv::StringRecord".into(), vec![]);
    let item = Shape::Fallible(Box::new(row), "csv::Error".into());
    let stream = Shape::Iterator(Box::new(item.clone()));
    let call = of_crate(Some(Receiver::Changes), &[], &stream, false, &[0]);
    assert_eq!(call.borrows, [0]);
    assert!(!call.fails);
    assert_eq!(from_rust(&stream), Conversion::Iterator(&item));
    assert!(of_crate(Some(Receiver::Changes), &[], &item, false, &[]).fails);
}

#[test]
fn callbacks_may_run_even_when_not_retained() {
    let callback = |is_static| {
        Shape::Function(Box::new(Closure {
            bounds: Bounds { is_static, ..Bounds::default() },
            takes: vec![Shape::Text],
            gives: Shape::Bool,
            raises: None,
        }))
    };

    let arguments = [Shape::Maybe(Box::new(callback(false))), callback(true)];
    let call = of_crate(None, &arguments, &Shape::Bool, false, &[]);
    assert_eq!(call.uses, [Use::Look, Use::Keep]);
    assert_eq!(call.runs, [Runs::Calls]);
    assert_eq!(call.moves, Moves::Nothing);
}

#[test]
fn conversions_keep_the_inner_rust_width_and_array_length() {
    let int = Shape::Int("usize".into());
    let optional = Shape::Maybe(Box::new(int.clone()));
    assert_eq!(to_rust(&optional), Conversion::Optional(&int));
    assert_eq!(to_rust(&int), Conversion::Fit("usize"));
    assert_eq!(from_rust(&int), Conversion::Rust("crn::count({0}, {line})"));
    assert_eq!(from_rust(&Shape::Int("u8".into())), Conversion::Rust("i64::from({0})"));

    let fixed = Shape::Array { len: 16, borrowed: true };
    assert_eq!(to_rust(&fixed), Conversion::Array { len: 16, borrowed: true });
    assert_eq!(from_rust(&fixed), Conversion::Rust("{0}.to_vec()"));
    let slice = Shape::Seen(Box::new(Shape::List(Box::new(int.clone()))));
    assert_eq!(from_rust(&slice), Conversion::Slice { item: &int, rust: "{0}.as_slice()" });
}

#[test]
fn paths_take_text_and_give_path_buffers() {
    let path = of_crate(None, &[Shape::Path], &Shape::Path, false, &[]);
    assert_eq!(path.uses, [Use::Look]);
    assert_eq!(path.gives, Gives::New);
    assert_eq!(to_rust(&Shape::Path), Conversion::Rust("std::path::Path::new({0})"));
    assert_eq!(from_rust(&Shape::Path), Conversion::Rust("{0}.to_path_buf()"));
}

#[test]
fn a_pair_can_keep_the_same_argument_twice() {
    let field = Shape::Open("T".to_owned());
    let read = of_crate(Some(Receiver::Looks), &[], &field, false, &[]);
    assert_eq!(read.gives, Gives::Pointer);
    let pair = Shape::Type("shop::Pair".into(), vec![field.clone()]);
    let call = of_crate(None, &[field.clone(), field], &pair, false, &[]);
    assert_eq!(call.uses, [Use::Keep, Use::Keep]);
    assert_eq!(call.gives, Gives::Shared);
    assert!(call.borrows.is_empty());
}
