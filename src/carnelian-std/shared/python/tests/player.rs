//! Functions over a class as the compiler would write them: a public one that enters, and its body.

use super::enter;
use crate::shared::python::{shared, Attached, HandleExt, Held, Shared};

/// The fields of the class.
pub(super) struct Player {
    pub(super) hp: i64,
}

/// A list that Python shares.
pub(super) type Team = Shared<Vec<Shared<Player>>>;

/// Makes one player healthier.
pub(super) fn heal(player: &Shared<Player>, by: i64) {
    enter(|at| heal_in(at, player, by))
}

/// The body of `heal`.
#[inline(never)]
pub(super) fn heal_in(at: &Attached<'_>, player: &Shared<Player>, by: i64) {
    player.borrow_mut_in(at).hp += by;
}

/// The weakest player of the team, the same object.
pub(super) fn weakest(team: &Team) -> Shared<Player> {
    enter(|at| weakest_in(at, team).into_handle())
}

/// The body of `weakest`.
pub(super) fn weakest_in<'a>(at: &'a Attached<'_>, team: &Team) -> Held<'a, Shared<Player>> {
    let mut weakest = team.borrow_in(at)[0].clone_in(at);
    let mut index = 1;

    while index < team.borrow_in(at).len() {
        let player = team.borrow_in(at)[index].clone_in(at);
        if player.borrow_in(at).hp < weakest.borrow_in(at).hp {
            weakest = player;
        }
        index += 1;
    }
    weakest
}

/// Heals the weakest player `rounds` times.
pub(super) fn rescue(team: &Team, rounds: usize) {
    enter(|at| {
        for _ in 0..rounds {
            heal_in(at, &weakest_in(at, team), 5);
        }
    })
}

/// A team of this many players.
pub(super) fn team(size: i64) -> Team {
    let made = |hp| shared(Player { hp });
    shared((0..size).map(|at| made(size - at)).collect())
}
