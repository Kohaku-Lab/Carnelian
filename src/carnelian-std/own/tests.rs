//! Every way to a part, and what each question lets through and stops.

use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use crate::own::{moving, At, Entry, Field, Given, Item, Lent, LentMut, Root};
use crate::Dict;

/// Where all of this stands.
pub const LINE: &str = "a.crn:7";
/// What is said when something would move.
const MOVES: &str = "a.crn:7: this would move what a name still stands for";

/// Something with two lists and another thing right in it.
#[derive(Default)]
struct Team {
    rows: Vec<i64>,
    away: Vec<i64>,
    best: i64,
}

/// What a line says when it stops, if it does.
pub fn stop<T>(run: impl FnOnce() -> T) -> Option<String> {
    let said = catch_unwind(AssertUnwindSafe(run)).err()?;
    Some(said.downcast_ref::<String>().expect("a stop says something").clone())
}

/// Whether a question stops.
pub fn moves<T>(run: impl FnOnce() -> T) -> bool {
    match stop(run) {
        Some(said) => {
            assert_eq!(said, MOVES);
            true
        }
        None => false,
    }
}

/// A name for the rows of a team.
fn rows<O: At<Team>>(of: O) -> Field<O, Team, Vec<i64>> {
    Field::new(of, "rows", |team| &team.rows, |team| &mut team.rows)
}

/// A name for the rows of a team that are away.
fn away<O: At<Team>>(of: O) -> Field<O, Team, Vec<i64>> {
    Field::new(of, "away", |team| &team.away, |team| &mut team.away)
}

/// A name for the best row of a team.
fn best<O: At<Team>>(of: O) -> Field<O, Team, i64> {
    Field::new(of, "best", |team| &team.best, |team| &mut team.best)
}

#[test]
fn items_behind_a_moved_one_stop_it() {
    let list = Root::new(vec![1, 2, 3]);
    let name = Item::new(&list, 1, LINE);

    let stops = |at: i64| moves(|| moving::from_item(&list, at, LINE));
    assert_eq!([0, 1, 2, 3].map(stops), [true, true, false, false]);
    assert_eq!([-1, -2, -3, -9].map(stops), [false, true, true, true]);

    drop(name);
    assert!(!stops(0));
}

#[test]
fn only_a_replaced_item_stops_it() {
    let list = Root::new(vec![1, 2, 3]);
    let _name = Item::new(&list, 1, LINE);

    let stops = |all: &[i64]| moves(|| moving::items(&list, all, LINE));
    assert!(stops(&[1]) && stops(&[-2]) && stops(&[0, 1]));
    assert!(!stops(&[0, 2]) && !stops(&[-1]) && !stops(&[]) && !stops(&[7]));
}

#[test]
fn a_swap_stops_unless_nothing_moves() {
    let list = Root::new(vec![1, 2, 3]);
    let _name = Item::new(&list, 1, LINE);

    let stops = |one, other| moves(|| moving::swapped(&list, one, other, LINE));
    assert!(stops(0, 1) && stops(1, 0) && stops(-2, 2));
    assert!(!stops(0, 2) && !stops(1, 1) && !stops(1, -2));
}

#[test]
fn a_stretch_moves_what_is_behind_it_when_its_length_changes() {
    let list = Root::new(vec![1, 2, 3, 4]);
    let _name = Item::new(&list, 2, LINE);

    let stops = |of, count| moves(|| moving::stretch(&list, of, count, LINE));
    assert!(stops(0..1, 0) && stops(0..0, 1) && stops(2..3, 1));
    assert!(!stops(0..2, 2) && !stops(3..4, 0) && !stops(4..4, 9) && !stops(0..0, 0));
}

#[test]
fn a_dict_stops_only_for_the_same_key() {
    let dict = Root::new(Dict::from_iter([("a".to_owned(), 1), ("b".to_owned(), 2)]));
    let name = Entry::new(&dict, "b".to_owned(), LINE);

    assert!(moves(|| moving::key(&dict, "b", LINE)));
    assert!(!moves(|| moving::key(&dict, "a", LINE)) && !moves(|| moving::key(&dict, "c", LINE)));
    let update = |all: [&str; 2]| moves(|| moving::keys(&dict, &all.map(str::to_owned), LINE));
    assert!(update(["c", "b"]) && !update(["c", "a"]));

    assert!(moves(|| moving::last_entry(&dict, LINE)));
    dict.borrow_mut().insert("c".to_owned(), 3);
    assert!(!moves(|| moving::last_entry(&dict, LINE)));

    moving::key(&dict, "a", LINE).remove("a");
    *name.borrow_mut() += 5;
    assert_eq!(dict.borrow().get("b"), Some(&7));
    drop(name);
    assert!(!moves(|| moving::anything(&dict, LINE)));
}

#[test]
fn every_step_of_a_way_counts() {
    let teams = Root::new(vec![
        Team { rows: vec![1, 2], ..Team::default() },
        Team { rows: vec![3], ..Team::default() },
    ]);
    let name = Item::new(rows(Item::new(teams.clone(), 0, LINE)), 1, LINE);

    assert!(moves(|| moving::from_item(&teams, 0, LINE)));
    assert!(!moves(|| moving::from_item(&teams, 1, LINE)));

    // Another name for the same team knows the first one, and one for the other team does not.
    let (same, other) = (Item::new(&teams, 0, LINE), Item::new(&teams, 1, LINE));
    assert!(moves(|| moving::field(&same, "rows", LINE)));
    assert!(!moves(|| moving::field(&same, "best", LINE)));
    assert!(!moves(|| moving::field(&other, "rows", LINE)));

    assert!(moves(|| drop(moving::from_item(&rows(&same), 1, LINE))));
    assert!(!moves(|| drop(moving::from_item(&rows(&other), 0, LINE))));
    assert!(moves(|| moving::anything(&same, LINE)));

    drop((name, same, other));
    assert!(!moves(|| moving::anything(&teams, LINE)));
}

#[test]
fn a_field_leaves_the_others_free() {
    let team = Root::new(Team { rows: vec![1], best: 4, ..Team::default() });
    let name = best(team.clone());

    team.borrow_mut().rows.push(2);
    *name.borrow_mut() += 1;
    assert_eq!((team.borrow().best, team.borrow().rows.len()), (5, 2));
    assert!(moves(|| moving::field(&team, "best", LINE)));
    let same = name.clone();
    drop(name);
    assert!(moves(|| moving::field(&team, "best", LINE)));
    drop(same);
    assert!(!moves(|| moving::field(&team, "best", LINE)));
}

#[test]
fn two_lists_of_one_object_are_two() {
    let team = Root::new(Team { rows: vec![1], away: vec![2], ..Team::default() });
    let _name = Item::new(rows(team.clone()), 0, LINE);

    assert!(moves(|| drop(moving::from_item(&rows(&team), 0, LINE))));
    assert!(!moves(|| drop(moving::from_item(&away(&team), 0, LINE))));
}

#[test]
fn a_way_goes_through_dicts_and_lists() {
    let dict = Root::new(Dict::from_iter([("a".to_owned(), vec![1]), ("b".to_owned(), vec![2])]));
    let of = |key: &str| Entry::new(dict.clone(), key.to_owned(), LINE);
    let name = Item::new(of("a"), 0, LINE);
    let same = name.clone();
    drop(name);

    assert!(moves(|| moving::key(&dict, "a", LINE)) && !moves(|| moving::key(&dict, "b", LINE)));
    assert!(moves(|| drop(moving::from_item(&of("a"), 0, LINE))));
    assert!(!moves(|| drop(moving::from_item(&of("b"), 0, LINE))));
    drop(same);
    assert!(!moves(|| moving::anything(&dict, LINE)));
}

#[test]
fn what_is_lent_has_names_of_its_own() {
    let mut inside = vec![1, 2, 3];
    let list = LentMut::new(&mut inside);
    let name = Item::new(&list, 1, LINE);

    assert!(moves(|| moving::from_item(&list, 0, LINE)));
    *name.borrow_mut() += 5;
    drop(name);
    moving::from_item(&list, 0, LINE).remove(0);
    assert_eq!((inside, *Lent::new(&4).borrow()), (vec![7, 3], 4));
}

#[test]
fn a_part_of_what_is_only_looked_at_has_a_name() {
    let team = Team { rows: vec![1, 2], ..Team::default() };
    let lent = Lent::new(&team);
    let name = Item::new(rows(&lent), -1, LINE);

    let same = name.clone();
    drop(name);
    assert_eq!(*same.borrow(), 2);
}

#[test]
fn one_place_or_another() {
    let (list, other) = (Root::new(vec![1]), Rc::new(RefCell::new(5)));
    for first in [true, false] {
        let one: Rc<dyn At<i64>> = match first {
            true => Rc::new(Item::new(list.clone(), 0, LINE)),
            false => other.clone(),
        };
        *one.borrow_mut() += 1;
    }
    assert_eq!((list.borrow()[0], *other.as_ref().borrow()), (2, 6));
}

#[test]
fn only_what_nobody_else_has_is_given() {
    let (one, list) = (Rc::new(RefCell::new(3)), Root::new(vec![1]));
    assert_eq!((one.given(LINE), list.given(LINE)), (3, vec![1]));

    let one = Rc::new(RefCell::new(3));
    let other = one.clone();
    let said = stop(|| one.given(LINE)).expect("the other one has it");
    assert_eq!(said, "a.crn:7: somebody else still has this, so it cannot stay here alone");
    assert_eq!(other.given(LINE), 3);

    // A name for a part has the whole, too.
    let list = Root::new(vec![1]);
    let _name = Item::new(list.clone(), 0, LINE);
    assert!(stop(|| list.given(LINE)).is_some());
}
