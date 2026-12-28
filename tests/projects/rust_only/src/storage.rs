//! Where the players are kept. This module is Rust, and uses one in Carnelian.

use crate::rank::{top_names, Player};
use crate::text::names::joined;

/// All players.
#[derive(Default)]
pub struct Storage {
    players: Vec<Player>,
}

impl Storage {
    /// Adds a player with some points.
    pub fn add(&mut self, name: &str, team: &str, points: f64) {
        self.players.push(Player::new(name.to_owned(), team.to_owned(), points));
    }

    /// The names of the best players on one line.
    pub fn best(&self, limit: i64) -> String {
        joined(&top_names(&self.players, limit), " > ")
    }

    /// All players in the order in which they came.
    pub fn players(&self) -> &[Player] {
        &self.players
    }
}
