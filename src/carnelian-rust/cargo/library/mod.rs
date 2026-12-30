//! What a program needs from `carnelian-std`.

mod paths;
mod project;

pub use paths::Library;
pub use project::is_listed;

#[cfg(test)]
mod tests;
