//! One name for places of two kinds, such as a field and an item of a list.
//!
//! A name for what may move knows its place, and each kind of place is a type of its own in Rust. A plain borrow does
//! not know it, so that whoever only looks can have one name for both.

use std::collections::{BTreeMap, BTreeSet};

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::choosing::homes;
use crate::homes::held::{Homes, Kind as Home, Layer};
use crate::homes::lent::parts::{changes, each, follows};
use crate::homes::lent::saying::{said, written};
use crate::homes::lent::Lends;
use crate::homes::{effects, Reach};
use crate::program::Program;
use crate::steps::{Body, Line, Link, Place, Slot, Step};

/// A function with how each of its things is had.
struct Known<'a> {
    program: &'a Program,
    name: &'a str,
    body: &'a Body,
    lends: &'a Lends,
    homes: Homes,
    /// For each slot, what it is a name for, one after the other.
    places: BTreeMap<Slot, Vec<(Place, &'a Line)>>,
}

/// Every name that is for places of two kinds where it has to know its place.
pub fn mixed(
    program: &Program,
    bodies: &[(String, Body)],
    reach: &Reach,
    lends: &Lends,
) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    let mut all = None;

    for (name, body) in bodies {
        let places = places(body);
        let is_twice = |(slot, all): (&Slot, &Vec<_>)| body.slots[*slot].is_part && all.len() > 1;
        if !places.iter().any(is_twice) {
            continue;
        }

        let all = all.get_or_insert_with(|| effects(bodies, reach));
        let homes = homes(body, reach, all);
        let known = Known { program, name, body, lends, homes, places };
        let slots = known.places.keys().copied();
        found.extend(slots.filter_map(|slot| known.refused(slot)));
    }
    found
}

/// What each slot is a name for.
fn places(body: &Body) -> BTreeMap<Slot, Vec<(Place, &Line)>> {
    let mut places: BTreeMap<_, Vec<_>> = BTreeMap::new();
    each(&body.lines, &mut |line| match &line.step {
        Step::Name { into, place } => {
            places.entry(*into).or_default().push((place.clone(), line));
        }
        Step::Put { place, from } if place.path.is_empty() => {
            places.entry(place.root).or_default().push((Place::of(*from), line));
        }
        _ => {}
    });
    places
}

impl Known<'_> {
    /// What is wrong with a slot, at the first line that changes something by this name.
    fn refused(&self, slot: Slot) -> Option<Diagnostic> {
        if self.homes.kinds[slot] != Home::Item && !self.is_copy(slot) {
            return None;
        }

        let known = self.places[&slot].iter();
        let mut known = known.filter_map(|(place, line)| {
            Some((self.kind_of(place, &mut BTreeSet::new())?, place, line))
        });
        let (kind, first, _) = known.next()?;
        let (_, other, line) = known.find(|(other, ..)| *other != kind)?;

        let names = self.names(slot);
        let mut changed = None;
        each(&self.body.lines, &mut |line| {
            let is_it = || changes(self.body, &line.step).iter().any(|one| names.contains_key(one));
            if changed.is_none() && is_it() {
                changed = Some(line);
            }
        });

        // The value of an `if` has no name of its own, but the variable that gets it does.
        let mut all = std::iter::once(&slot).chain(names.keys());
        let name = all.find_map(|one| self.body.slots[*one].name.as_ref());
        let what = name.map_or_else(|| "this".to_owned(), |name| format!("`{name}`"));
        let [first, other] = [first, other].map(|place| self.said(place));

        let message = format!(
            "{what} may be `{first}` or `{other}`, and one name cannot stand for both here yet"
        );
        let way = changed.map_or_else(String::new, |line| way(self.body, line));
        let wrong = Diagnostic::new(Kind::Type, changed.unwrap_or(line).span, message);
        Some(
            wrong
                .or("in the branch of the one", format!("{first}{way}"))
                .or("and in that of the other", format!("{other}{way}")),
        )
    }

    /// The slots by which a function gets to a thing, and to what stands in it.
    fn names(&self, slot: Slot) -> BTreeMap<Slot, ()> {
        let mut names = BTreeMap::from([(slot, ())]);
        loop {
            let before = names.len();
            each(&self.body.lines, &mut |line| follows(self.body, &line.step, &mut names));
            if names.len() == before {
                return names;
            }
        }
    }

    /// The type that a name for a place has in Rust, or `None` where only one is possible.
    fn kind_of(&self, place: &Place, seen: &mut BTreeSet<Slot>) -> Option<String> {
        let root = place.root;
        let Some(link) = place.path.first() else {
            let copy = self.is_copy(root).then(|| "a copy".to_owned());
            return copy.or_else(|| self.kind_of_slot(root, seen));
        };
        if matches!(self.homes.kinds[root], Home::View(Layer::Data) | Home::Change(_)) {
            return Some("lent".to_owned());
        }

        let around = self.kind_of_slot(root, seen).unwrap_or_else(|| self.around(root));
        let link = match link {
            Link::Item(_) => "item",
            Link::Key(_) => "entry",
            Link::Field(_) => "field",
            Link::Known => "present",
            Link::Part(_) => return None,
        };
        Some(format!("{link} of {} in {around}", self.body.slots[root].ty.bare()))
    }

    /// The same for all that a slot is another name for.
    fn kind_of_slot(&self, slot: Slot, seen: &mut BTreeSet<Slot>) -> Option<String> {
        if self.homes.kinds[slot] != Home::Item || !seen.insert(slot) {
            return None;
        }
        self.places.get(&slot)?.iter().find_map(|(place, _)| self.kind_of(place, seen))
    }

    /// Whether a slot has a copy of what stands right in an enum, which nobody can tell from that.
    fn is_copy(&self, slot: Slot) -> bool {
        self.homes.in_enums[slot] && self.homes.kinds[slot] == Home::Shared
    }

    /// How a function has the thing in which it names a place.
    fn around(&self, slot: Slot) -> String {
        let kept = &self.body.slots[slot];
        let is_given = kept.given.is_some() && !kept.is_view && !kept.is_own;
        let is_anywhere = is_given
            && self.program.needs.placed.contains(&kept.ty.to_string())
            && self.lends.get(self.name).is_some_and(|all| all.contains(&slot));

        match (is_anywhere, self.homes.guests[slot]) {
            (true, _) => "anything".to_owned(),
            (_, true) => "a guest".to_owned(),
            _ => "a pointer".to_owned(),
        }
    }

    /// How the program writes a place.
    fn said(&self, place: &Place) -> String {
        let root = said(self.body, place.root).map_or_else(|| "...".to_owned(), |(text, _)| text);
        place.path.iter().fold(root, |all, link| all + &written(self.body, link))
    }
}

/// What follows the name in a line that changes something, as far as that is short.
fn way(body: &Body, line: &Line) -> String {
    match &line.step {
        Step::Put { place, .. } => {
            let path = place.path.iter().map(|link| written(body, link)).collect::<String>();
            format!("{path} = ...")
        }
        _ => String::new(),
    }
}
