//! A package with different operations for different contents.

/// A product name and the number in a box.
pub struct Boxed<T>(pub T, pub i64);

/// A label in its original order or a reversed copy.
pub fn label(bytes: &[u8], reverse: bool) -> std::borrow::Cow<'_, [u8]> {
    if reverse {
        std::borrow::Cow::Owned(bytes.iter().rev().copied().collect())
    } else {
        std::borrow::Cow::Borrowed(bytes)
    }
}

/// The number of packages in the selected span.
pub fn span(bounds: std::ops::Range<usize>) -> usize {
    bounds.len()
}

/// Whether a package number falls in the selected bounds.
pub fn covers(bounds: impl std::ops::RangeBounds<i64>, number: i64) -> bool {
    bounds.contains(&number)
}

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
