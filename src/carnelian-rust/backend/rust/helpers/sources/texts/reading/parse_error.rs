//! Texts that are no numbers.

/// A text could not be read as what it should be.
#[derive(Debug)]
pub struct ParseError {
    pub message: String,
    #[doc(hidden)]
    pub __prior: Vec<std::sync::Arc<dyn std::error::Error + Send + Sync>>,
}

#[allow(dead_code)]
impl ParseError {
    /// Earlier errors in the order they crossed cleanup.
    pub fn contexts(&self) -> impl Iterator<Item = &(dyn std::error::Error + 'static)> {
        self.__prior.iter().map(|value| value.as_ref() as _)
    }

    /// The shared earlier failures.
    #[doc(hidden)]
    pub fn __prior(&self) -> &[std::sync::Arc<dyn std::error::Error + Send + Sync>] {
        &self.__prior
    }

    /// The error with preceding failures attached.
    #[doc(hidden)]
    pub fn __during(mut self, mut earlier: Vec<std::sync::Arc<dyn std::error::Error + Send + Sync>>, append: bool) -> Self {
        if append { self.__prior.append(&mut earlier); }
        else { earlier.append(&mut self.__prior); self.__prior = earlier; }
        self
    }
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.message)
    }
}

impl std::error::Error for ParseError {}
