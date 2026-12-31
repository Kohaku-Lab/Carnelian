//! Literal text and the values between its segments.

/// A template with one more literal segment than values.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Template<V> {
    strings: Vec<String>,
    values: Vec<V>,
}

impl<V> Default for Template<V> {
    /// An empty literal has one empty segment and no values.
    fn default() -> Self {
        Self::new(vec![String::new()], Vec::new())
    }
}

impl<V> Template<V> {
    /// A template built from a literal.
    ///
    /// # Panics
    /// If there is not exactly one more string than there are values.
    pub fn new(strings: Vec<String>, values: Vec<V>) -> Self {
        assert_eq!(strings.len(), values.len() + 1, "a template ends in a literal string");
        Self { strings, values }
    }

    /// The literal segments, including the one after the last value.
    pub fn strings(&self) -> &[String] {
        &self.strings
    }

    /// The original values in source order.
    pub fn values(&self) -> &[V] {
        &self.values
    }
}

impl<V: crate::Apart> crate::Apart for Template<V> {
    fn apart_in(&self, copies: &mut crate::Copies) -> Self {
        Self::new(self.strings.clone(), self.values.apart_in(copies))
    }
}
