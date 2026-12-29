//! Orders of a shop: the types are in Rust, and what happens to them is in Carnelian.

pub mod log;
pub mod model;

include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));

/// A desk that keeps the summary of the last order, which is a type of the `.crn` file.
#[derive(Debug, Default)]
pub struct Desk {
    pub last: Option<desk::Summary>,
}

/// Every kind of thing that a `.crn` file declares, in the Rust that such a file takes from.
#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    pub answer: desk::Answer,
    pub both: desk::Pair<i64>,
    pub mood: Held,
}

/// Copied by Rust, and so is the enum in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held(pub desk::Mood, pub i64);

impl priced::Priced for Board {
    fn price(&self) -> i64 {
        self.both.first + self.both.second + self.mood.1
    }
}

impl Desk {
    pub fn close(&mut self, order: &model::Order) -> i64 {
        let summary = desk::sum_up(order);
        let total = summary.total;
        self.last = Some(summary);
        total
    }
}
