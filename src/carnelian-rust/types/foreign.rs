//! Types that a Rust crate brings along.

/// A type of a crate, with what a program has to know about its values.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Foreign {
    /// The path that Rust knows it by, such as `regex::Regex`.
    pub path: String,
    /// Whether a value looks into something else, and cannot outlive that.
    pub borrows: bool,
    /// Whether its values can be copied.
    pub is_clone: bool,
}

impl Foreign {
    /// The last part of its path.
    pub fn name(&self) -> &str {
        self.path.rsplit("::").next().unwrap_or(&self.path)
    }

    /// Whether a value stays where it was made, because nothing else could keep it.
    pub fn stays(&self) -> bool {
        self.borrows || !self.is_clone
    }
}
