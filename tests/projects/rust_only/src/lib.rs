//! Players and their points.

mod storage;
pub mod text;

include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));

pub use rank::{count_by_team, top_names, Player};
pub use storage::Storage;
