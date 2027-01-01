//! The shared parse failure used across module boundaries.

use std::error::Error;
use std::fmt::{self, Display};

/// A parse error crossing file boundaries as an open error.
#[derive(Clone, Debug)]
pub struct Parsed {
    pub message: String,
    #[doc(hidden)]
    pub __prior: Vec<std::sync::Arc<dyn Error + Send + Sync>>,
}

impl Display for Parsed {
    /// The text of a failed conversion.
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.message)
    }
}

impl Error for Parsed {}
