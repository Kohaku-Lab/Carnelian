//! What Python has of parts, and what happens when they move.
//!
//! - `threads`: another thread that waits for its turn meanwhile

mod threads;

use std::sync::Once;

use pyo3::Python;

use crate::own::handed::{Fixed, Hands, Held, Whole};
use crate::own::python::{shared, Shared};
use crate::own::{moving, At, Field, Item, Present};
use crate::shared::python::{own, Shared as Alone};

/// Runs a test on a thread that is attached to Python.
fn attached(test: impl FnOnce()) {
    static START: Once = Once::new();
    START.call_once(Python::initialize);
    Python::attach(|py| {
        own(py).unwrap();
        test();
    });
}

/// A thing with parts of its own kind.
#[derive(Debug)]
struct Player {
    hp: i64,
    kids: Vec<Player>,
}

/// A thing that may have one in it.
struct Bench {
    spare: Option<Player>,
}

/// What an object of Python for a player has.
type One = Held<Shared<Player>>;
/// What a list of Python for the kids of one has.
type Row = Held<Shared<Vec<Player>>>;

/// A player with one kid for each number.
fn player(hp: i64, kids: &[i64]) -> Player {
    let kids = kids.iter().map(|hp| player(*hp, &[])).collect();
    Player { hp, kids }
}

/// An object of Python for a new player.
fn object(hp: i64, kids: &[i64]) -> One {
    Held::whole(shared(player(hp, kids)))
}

/// The row of kids, as Python gets it.
fn kids(of: &One) -> Row {
    let of = of.fixed().unwrap();
    Held::part(Field::new(of, "kids", |one| &one.kids, |one| &mut one.kids))
}

/// A kid, as Python gets it.
fn kid(of: &One, at: i64) -> One {
    Held::part(Item::new(kids(of).fixed().unwrap(), at, "python"))
}

/// Its number, or why there is none.
fn hp(of: &One) -> Result<i64, String> {
    of.fixed().map(|one| one.borrow().hp)
}

/// Takes the first kid away, as Carnelian does.
fn drop_first(of: &One, line: &str) {
    let of = kids(of).fixed().unwrap();
    moving::from_item(&of, 0, line).remove(0);
}

#[test]
fn a_part_changes_where_it_is() {
    attached(|| {
        let team = object(0, &[1, 2]);
        kid(&team, 0).fixed().unwrap().borrow_mut().hp = 5;
        assert_eq!(hp(&kid(&team, 0)), Ok(5));
    });
}

#[test]
fn a_name_of_python_gives_way_and_says_what_moved_it_first() {
    attached(|| {
        let team = object(0, &[1, 2, 3]);
        let last = kid(&team, 2);
        drop_first(&team, "a.crn:1");
        drop_first(&team, "a.crn:2");
        assert_eq!(hp(&last).unwrap_err(), "a.crn:1 moved what this stood for; look it up again");
        assert_eq!(hp(&kid(&team, 0)), Ok(3));
    });
}

#[should_panic(expected = "a.crn:9: this would move what a name still stands for")]
#[test]
fn an_argument_stays_until_the_call_is_over() {
    attached(|| {
        let team = object(0, &[1]);
        let _during = kid(&team, 0).fixed().unwrap().pinned();
        drop_first(&team, "a.crn:9");
    });
}

#[test]
fn a_change_of_places_with_nothing_ends_no_name() {
    attached(|| {
        let team = object(0, &[1, 2]);
        let first = kid(&team, 0);
        drop(moving::swapped(&kids(&team).fixed().unwrap(), 0, 9, "a.crn:1"));
        assert_eq!(hp(&first), Ok(1));
    });
}

#[test]
fn an_object_goes_on_where_it_was_put() {
    attached(|| {
        let (team, new) = (object(0, &[]), object(7, &[8]));
        let inner = kid(&new, 0);
        let row = kids(&team).fixed().unwrap();

        let mut hands = Hands::into(&row);
        hands.ask(&new).unwrap();
        row.borrow_mut().push(hands.take(&new, "append()"));
        new.becomes(Item::new(row, 0, "python"));

        new.fixed().unwrap().borrow_mut().hp = 9;
        assert_eq!(hp(&kid(&team, 0)), Ok(9));
        assert_eq!(hp(&inner).unwrap_err(), "append() moved what this stood for; look it up again");
    });
}

#[test]
fn nothing_leaves_when_one_of_them_cannot() {
    attached(|| {
        let (free, twice, team) = (object(1, &[]), object(2, &[3]), object(0, &[4]));
        let pointer: Fixed<_> = twice.fixed().unwrap();
        let mut hands = Hands::new();

        assert_eq!(hands.ask(&free), Ok(()));
        assert!(hands.ask(&free).unwrap_err().starts_with("the same object cannot stand in two"));
        assert!(hands.ask(&twice).unwrap_err().starts_with("something else still has this"));
        assert!(hands.ask(&kid(&team, 0)).unwrap_err().starts_with("it stands in another place"));
        drop(pointer);
        assert_eq!((hp(&free), hp(&twice)), (Ok(1), Ok(2)));
        assert_eq!(hands.ask(&twice), Ok(()));
    });
}

#[test]
fn a_part_found_by_another_object_ends_too() {
    attached(|| {
        let one = object(1, &[2]);
        let inner = kid(&Held::whole(one.fixed().unwrap().pointer().unwrap().clone()), 0);
        let mut hands = Hands::new();
        hands.ask(&one).unwrap();
        assert_eq!(hands.take(&one, "take").hp, 1);
        assert_eq!(hp(&inner).unwrap_err(), "take moved what this stood for; look it up again");
        assert_eq!(hp(&one).unwrap_err(), "this was given to take; give copy.copy(...)");
    });
}

#[test]
fn what_somebody_keeps_of_a_part_holds_the_whole() {
    attached(|| {
        let one = object(1, &[2]);
        let inner = kid(&one, 0).fixed().unwrap();
        assert!(Hands::new().ask(&one).is_err());
        drop(inner);
        assert_eq!(Hands::new().ask(&one), Ok(()));
    });
}

#[test]
fn a_thing_does_not_go_into_itself() {
    attached(|| {
        let one = object(1, &[2]);
        let deep = kids(&kid(&one, 0)).fixed().unwrap();
        let why = Hands::into(&deep).ask(&one).unwrap_err();
        assert_eq!(why, "an object cannot stand right inside of itself");
    });
}

#[test]
fn what_is_in_an_option_has_the_name_of_its_field() {
    attached(|| {
        let of = shared(Bench { spare: Some(player(3, &[])) });
        let field = Field::new(of.clone(), "spare", |b| &b.spare, |b| &mut b.spare);
        let spare: One = Held::part(Present::new(field, "python"));

        assert_eq!(hp(&spare), Ok(3));
        moving::field(&of, "spare", "a.crn:4").spare = None;
        assert!(hp(&spare).unwrap_err().starts_with("a.crn:4 moved"));
    });
}

#[test]
fn a_thing_without_parts_leaves_as_well() {
    attached(|| {
        let one: Held<Alone<String>> = Held::whole(Whole::begun("a".to_owned()));
        let second = one.fixed().unwrap();
        assert!(Hands::new().ask(&one).is_err());
        drop(second);
        let mut hands = Hands::new();
        hands.ask(&one).unwrap();
        assert_eq!(hands.take(&one, "take"), "a");
    });
}
