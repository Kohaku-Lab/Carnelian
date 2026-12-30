//! The representation on each side of a public Rust signature.

use std::collections::HashSet;

use crate::homes::{Home, Layer};
use crate::layout::{abilities, field, parameter, rust, share, shared, stored};
use crate::program::{Mode, Param, Program};
use crate::types::{ClassName, Foreign, Type};

/// A data class whose public handle has its own name.
fn player() -> Type {
    Type::Class(ClassName::of("Player", false, &HashSet::new()), Vec::new())
}

/// Only the layer immediately following `own` becomes data.
#[test]
fn each_layer_decides_separately() {
    let team = Type::List(Box::new(player()));
    let packed = Type::List(Box::new(Type::Own(Box::new(player()))));
    assert_eq!(stored(&team), "crn::Shared<Vec<PlayerRef>>");
    assert_eq!(rust(&team, Home::Own), "Vec<PlayerRef>");
    assert_eq!(rust(&packed, Home::View(Layer::Data)), "&[Player]");
    assert_eq!(rust(&packed, Home::Change(Layer::Data)), "&mut Vec<Player>");
    assert_eq!(rust(&player(), Home::View(Layer::Pointer)), "&PlayerRef");
    assert_eq!(rust(&player(), Home::View(Layer::Data)), "&Player");

    let pair = Type::Tuple(vec![team, Type::Own(Box::new(packed))]);
    assert_eq!(stored(&pair), format!("({}, Vec<Player>)", shared("Vec<PlayerRef>")));
    assert_eq!(share("one"), "crn::shared(one)");
}

/// The heads do not depend on whether the body happens to keep an input.
#[test]
fn public_arguments_follow_their_words() {
    let mut arg = Param::new("p", player(), Mode::Mutable);
    assert_eq!(parameter(&arg), "&PlayerRef");
    arg.is_view = true;
    assert_eq!(parameter(&arg), "&mut Player");
    assert_eq!(parameter(&Param::new("x", Type::Str, Mode::Read)), "&str");
    assert_eq!(parameter(&Param::new("x", Type::Int, Mode::Read)), "i64");
    assert_eq!(parameter(&Param::new("x", Type::Bytes, Mode::Take)), "Vec<u8>");

    let maybe = Type::Str.or_none();
    assert_eq!(parameter(&Param::new("s", maybe.clone(), Mode::Read)), "&Option<String>");
    assert_eq!(parameter(&Param::new("s", maybe, Mode::Take)), "Option<String>");
}

/// A recursive optional has its box inside the option.
#[test]
fn optional_storage() {
    let mut part = Param::new("one", player().or_none(), Mode::Read);
    assert_eq!(field(&part), "Option<PlayerRef>");
    part.boxed = true;
    assert_eq!(field(&part), "Option<Box<PlayerRef>>");
}

/// A generic Rust field preserves identity; an ordinary Rust argument receives the data.
#[test]
fn rust_types_hold_arguments_by_position() {
    let foreign = Foreign {
        path: "shop::Pair".to_owned(),
        args: vec![player(), player()],
        stored: vec![1],
        ..Foreign::default()
    };
    let pair = Type::Rust(Box::new(foreign));
    assert_eq!(rust(&pair, Home::Own), "shop::Pair<Player, PlayerRef>");
    assert_eq!(stored(&pair), "shop::Pair<Player, PlayerRef>");
    assert!(!abilities(&Program::default(), &pair, Home::Shared).clone);
}

/// Nested pointers are not hidden by a tuple or an owned outer list.
#[test]
fn thread_and_copy_properties_reach_every_slot() {
    let program = Program::default();
    let row = Type::List(Box::new(Type::Int));
    let table = Type::List(Box::new(row.clone()));
    let pair = Type::Tuple(vec![Type::Int, row.clone().or_none()]);
    assert!(abilities(&program, &row, Home::Own).send);
    assert!(!abilities(&program, &table, Home::Own).send);
    assert!(!abilities(&program, &pair, Home::Value).send);
    assert!(abilities(&program, &pair, Home::Value).clone);
    assert!(!abilities(&program, &pair, Home::Value).copy);

    let file = Type::Rust(Box::new(Foreign { path: "std::fs::File".into(), ..Foreign::default() }));
    assert!(!abilities(&program, &file, Home::Own).clone);
    assert!(!abilities(&program, &row, Home::Change(Layer::Data)).copy);
}
