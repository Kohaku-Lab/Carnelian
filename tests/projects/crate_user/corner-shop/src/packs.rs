//! A package with different operations for different contents.

/// A single item in a package.
pub struct Pack<T>(T);

impl Pack<i64> {
    /// A package with the specified count.
    pub fn fill(value: i64) -> Self {
        Self(value)
    }

    /// An empty package.
    pub fn blank() -> Self {
        Self(0)
    }

    /// Its count.
    pub fn get(&self) -> i64 {
        self.0
    }
}

impl Pack<bool> {
    /// A package with a flag.
    pub fn fill(value: bool) -> Self {
        Self(value)
    }

    /// A package with an unset flag.
    pub fn blank() -> Self {
        Self(false)
    }

    /// Its flag.
    pub fn get(&self) -> bool {
        self.0
    }
}
