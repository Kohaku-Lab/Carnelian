//! What a function moves or replaces of the things that stand right in what it gets.
//!
//! A name for such a thing knows its place. The function that is only lent the thing around it cannot see the names
//! of its callers, so the caller has to ask for them before the call.

use std::collections::BTreeMap;

use crate::contracts::Moves;
use crate::homes::choosing::operation;
use crate::homes::flow::Flow;
use crate::homes::owners::Owner;
use crate::homes::{Reach, Summaries};
use crate::program::{Mode, Moved, MovedAt, Program};
use crate::steps::{Does, Link, Place, Slot};
use crate::types::Type;

impl Flow<'_> {
    /// Notes that things which stand right in the one in a slot get another place, or none.
    pub fn moves(&mut self, slot: Slot) {
        let ty = self.body.slots[slot].ty.bare().clone();
        if self.reach.has_things(&ty) {
            self.moves_of(slot, &ty);
        }
    }

    /// The same for a thing of a type, which may be the one in the slot or something in it.
    pub fn moves_of(&mut self, slot: Slot, ty: &Type) {
        let owned = self.of(slot);
        let is_itself = self.body.slots[slot].ty.bare() == ty;
        let shares = if is_itself { owned.itself } else { owned.all() };

        for (owner, from) in shares.iter() {
            let Owner::Param(param) = owner else { continue };
            let all = self.summary.moves.entry(*param).or_default();
            if self.reach.holds(from, ty) && !all.contains(ty) {
                all.push(ty.clone());
            }
        }
    }

    /// Something new at a place changes what has it, and takes the place of what was there.
    pub fn changes_at(&mut self, place: &Place) {
        self.changes(place.root);
        let is_moved = match place.path.last() {
            Some(Link::Field(name)) => {
                self.reach.is_own_field(&self.body.slots[place.root].ty, name)
            }
            Some(_) => true,
            None => false,
        };
        if is_moved {
            self.moves(place.root);
        }
    }

    /// What an operation of the language moves, by its row.
    pub fn moves_by(&mut self, does: &Does, args: &[Slot], into: Option<Slot>) {
        let row = operation(self.body, does, args, into);
        if row.is_some_and(|row| row.moves != Moves::Nothing) {
            self.moves(args[0]);
        }
    }

    /// Lines in Rust may do anything with what the function got, and nothing is known behind them.
    pub fn moves_all(&mut self) {
        for slot in 0..self.body.slots.len() {
            if self.body.slots[slot].given == Some(Mode::Mutable) {
                self.moves(slot);
            }
        }
        self.state = None;
    }
}

/// For the parameters of each function what they lose, as its callers ask for it.
pub fn moved(summaries: &Summaries) -> BTreeMap<String, MovedAt> {
    let all = summaries.iter().map(|(name, one)| {
        let moved = one.moves.iter().map(|(at, types)| {
            let itself = one.takes.get(*at).is_some_and(|ty| types.contains(ty.bare()));
            (*at, Moved { itself, types: types.clone() })
        });
        (name.clone(), moved.collect())
    });
    all.collect()
}

/// Whether a type is written with one that only the caller knows.
fn is_open(ty: &Type) -> bool {
    match ty.held() {
        Type::Param(_) | Type::Any(..) => true,
        Type::List(item) | Type::Set(item) | Type::Maybe(item) => is_open(item),
        Type::Dict(key, item) => is_open(key) || is_open(item),
        Type::Tuple(all) | Type::Class(_, all) => all.iter().any(is_open),
        _ => false,
    }
}

/// Whether a call of a function may move something that stands right in this argument, however deep.
pub fn may_move(program: &Program, reach: &Reach, name: &str, at: usize, ty: &Type) -> bool {
    let Some(moved) = program.moved.get(name).and_then(|all| all.get(&at)) else { return false };
    let mut inside = reach.directly(ty);
    inside.retain(|one| reach.has_own_things(one));

    let is_there = |one: &Type| {
        let one = one.with_pointers();
        is_open(&one) && !inside.is_empty() || inside.iter().any(|ty| ty.with_pointers() == one)
    };
    moved.itself && reach.has_own_things(ty) || moved.types.iter().any(is_there)
}
