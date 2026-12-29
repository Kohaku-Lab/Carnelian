//! Editor queries on source declarations and the checked parts of open files.

mod actions;
mod completion;
mod declarations;
mod files;
mod lookup;
mod references;
mod signature;
mod typed;

pub use files::Index;
