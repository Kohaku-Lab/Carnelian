//! The `carnelian` command. The binary and `python -m carnelian` both run this.

mod explain;
mod files;
mod nearby;
mod run;

pub use run::run;

#[cfg(test)]
mod tests;
