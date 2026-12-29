//! Which arguments a parameter receives.

/// The place a parameter has in a call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Passing {
    #[default]
    Either,
    Keyword,
    Args,
    Options,
}

impl Passing {
    /// The stars before this parameter.
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Args => "*",
            Self::Options => "**",
            _ => "",
        }
    }

    /// Whether this parameter takes a collection of extra arguments.
    pub fn collects(self) -> bool {
        matches!(self, Self::Args | Self::Options)
    }
}
