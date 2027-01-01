//! What a value may hold where a program names a class that others are a kind of, or a trait.

use crate::check::{check, Near};
use crate::homes::Reach;
use crate::imports::Apis;
use crate::program::Program;
use crate::source::SourceFile;
use crate::syntax::parse;
use crate::types::{Foreign, Type};

/// Two kinds of an animal, and a class with a field for each way to have one.
const FAMILY: &str = concat!(
    "class Tag:\n",
    "    word: str\n",
    "trait Walks:\n",
    "    def walk(self) -> int\n",
    "class Animal:\n",
    "    hp: int\n",
    "class Dog(Animal, Walks):\n",
    "    tricks: list[str]\n",
    "    fleas: own list[int]\n",
    "    def walk(self) -> int:\n",
    "        return 4\n",
    "class Cat(Animal):\n",
    "    toys: list[str]\n",
    "    def __eq__(self, other: Cat) -> bool:\n",
    "        return True\n",
    "class Stone:\n",
    "    kg: int\n",
    "class Yard:\n",
    "    animal: Animal\n",
    "    dog: Dog\n",
    "    stone: Stone\n",
    "    walker: any Walks\n",
    "    kept: own Animal\n",
    "    own_dog: own Dog\n",
    "    words: list[str]\n",
    "    tag: Tag\n",
);

/// The family as one file sees it, and which of its classes others in the project are a kind of.
fn family(parents: &[&str]) -> Program {
    let file = SourceFile::new("a.crn", FAMILY);
    let (module, found) = parse(&file);
    assert!(found.is_empty(), "{found:?}");

    let (mut program, found, _) = check(&module, &file, &Apis::new(), &Near::new());
    assert!(found.is_empty(), "{found:?}");
    program.parents = parents.iter().map(|one| one.to_string()).collect();
    program
}

/// The type of a field of `Yard`.
fn field(program: &Program, name: &str) -> Type {
    let yard = program.classes.iter().find(|one| one.name.path == "Yard").unwrap();
    yard.fields.iter().find(|one| one.name == name).unwrap().ty.clone()
}

#[test]
fn a_class_may_hold_what_those_below_it_do() {
    let program = family(&[]);
    let reach = Reach::new(&program);
    let words = field(&program, "words");

    for name in ["animal", "dog", "walker"] {
        assert!(reach.holds(&field(&program, name), &words), "{name}");
        assert!(reach.has_things(&field(&program, name)), "{name}");
    }
    assert!(!reach.holds(&field(&program, "stone"), &words));

    // The lists of a dog and of a cat are two places.
    let lists = reach.inside(&field(&program, "animal"));
    assert_eq!(lists.iter().filter(|one| **one == words).count(), 2);
}

#[test]
fn what_stands_right_in_a_place_has_the_fields_of_its_own_class() {
    let program = family(&[]);
    let reach = Reach::new(&program);

    assert_eq!(reach.exactly(&field(&program, "kept")), [Type::Int]);
    let around = Type::Tuple(vec![field(&program, "kept")]);
    assert_eq!(reach.directly(&around).len(), 2);

    // A name for an animal may be one for a dog, in which the fleas stand.
    assert_eq!(reach.directly(&field(&program, "animal")).len(), 2);
}

#[test]
fn one_object_may_have_the_type_of_its_class_and_of_one_above() {
    let program = family(&[]);
    let reach = Reach::new(&program);
    let [animal, dog, stone] = ["animal", "dog", "stone"].map(|name| field(&program, name));

    assert!(reach.may_be(&animal, &dog) && reach.may_be(&dog, &animal));
    assert!(!reach.may_be(&animal, &stone));
    assert!(reach.holds(&dog, &animal) && reach.meet(&animal, &dog));
}

#[test]
fn a_class_below_may_say_how_it_is_compared() {
    let program = family(&[]);
    let reach = Reach::new(&program);
    assert!(reach.has_methods(&field(&program, "animal")));
    assert!(!reach.has_methods(&field(&program, "dog")));
    assert!(!reach.has_methods(&field(&program, "stone")));
}

#[test]
fn nobody_knows_what_a_class_of_another_file_adds() {
    let program = family(&["Stone"]);
    let reach = Reach::new(&program);
    let [stone, words, tag] = ["stone", "words", "tag"].map(|name| field(&program, name));

    assert!(reach.hides(&stone) && reach.is_open(&stone) && !reach.hides(&tag));
    assert!(reach.holds(&stone, &words) && reach.holds(&stone, &tag));
    assert!(!reach.holds(&stone, &Type::Str));
    assert!(reach.has_methods(&stone) && reach.runs_at_its_end(&stone));

    let alone = family(&[]);
    let reach = Reach::new(&alone);
    assert!(!reach.hides(&stone) && !reach.has_methods(&stone) && !reach.runs_at_its_end(&stone));
}

#[test]
fn a_copy_from_a_crate_cannot_run_code_when_replaced() {
    let reach = Reach::new(&Program::default());
    let guard = Type::Rust(Box::new(Foreign {
        path: "shop::Guard".into(),
        is_clone: true,
        ..Foreign::default()
    }));
    assert!(reach.runs_at_its_end(&guard));

    let id = Type::Rust(Box::new(Foreign {
        path: "shop::Id".into(),
        args: vec![guard.clone()],
        is_copy: true,
        is_clone: true,
        ..Foreign::default()
    }));

    assert!(!reach.runs_at_its_end(&id));
    assert!(!reach.runs_at_its_end(&Type::List(Box::new(id.clone()))));
    assert!(reach.runs_at_its_end(&Type::Tuple(vec![id, guard])));
}

#[test]
fn what_stands_in_a_place_may_be_lent_as_a_class_above() {
    let placed = family(&[]).needs.placed;
    assert!(placed.contains("Dog") && placed.contains("Animal"));
    assert!(!placed.contains("Cat") && !placed.contains("Stone"));
}
