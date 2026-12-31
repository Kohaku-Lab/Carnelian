//! Earlier errors that stay on the thread that received them.

/// An earlier error retained on this thread, possibly from a portable context.
#[derive(Clone, Debug)]
pub enum LocalPrior {
    Local(std::rc::Rc<dyn std::error::Error>),
    Portable(Prior),
}

impl LocalPrior {
    /// The original concrete error.
    pub fn error(&self) -> &(dyn std::error::Error + 'static) {
        match self {
            Self::Local(value) => value.as_ref(),
            Self::Portable(value) => value.as_ref(),
        }
    }
}
