//! Events that wait, and which of them a turn may take. It knows of nothing else.

#[cfg(test)]
mod tests;

include!(concat!(env!("OUT_DIR"), "/creature/queue/carnelian.rs"));

pub use waiting::{JoinLimits, Queue, QueuedEvent};

impl Eq for QueuedEvent {}
impl Copy for JoinLimits {}
