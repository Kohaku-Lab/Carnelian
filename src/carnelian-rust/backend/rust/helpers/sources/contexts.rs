//! Earlier errors attached to a failing cleanup.

/// An earlier error that can travel with an IO error or a worker result.
pub type Prior = std::sync::Arc<dyn std::error::Error + Send + Sync>;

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

/// An IO error with the other errors that were in flight when it occurred.
#[derive(Debug)]
struct Closing {
    error: std::io::Error,
    earlier: Vec<Prior>,
}

impl std::fmt::Display for Closing {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.error, out)
    }
}

impl std::error::Error for Closing {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.error.source()
    }
}

/// Earlier errors in exit order, independent of an explicit cause.
pub trait Contexts {
    /// Every earlier error, including earlier cleanups.
    fn contexts(&self) -> impl Iterator<Item = &(dyn std::error::Error + 'static)>;
}

impl Contexts for std::io::Error {
    fn contexts(&self) -> impl Iterator<Item = &(dyn std::error::Error + 'static)> {
        io_previous(self).iter().map(|error| error.as_ref() as _)
    }
}

/// A writer's earlier errors, without interpreting a foreign IO payload.
pub fn io_previous(error: &std::io::Error) -> &[Prior] {
    let closing = error.get_ref().and_then(|e| e.downcast_ref::<Closing>());
    closing.map_or(&[], |e| e.earlier.as_slice())
}

/// The error of a writer, with its previous errors and those of the other branches.
pub fn io_failed(error: std::io::Error, mut earlier: Vec<Prior>, append: bool) -> std::io::Error {
    if earlier.is_empty() {
        return error;
    }
    let kind = error.kind();
    let error = match error.downcast::<Closing>() {
        Ok(mut closing) => {
            if append {
                closing.earlier.append(&mut earlier);
                earlier = closing.earlier;
            } else {
                earlier.append(&mut closing.earlier);
            }
            closing.error
        }
        Err(error) => error,
    };
    std::io::Error::new(kind, Closing { error, earlier })
}

/// The recorded class name and message of an error that cannot cross a thread boundary.
#[derive(Debug)]
pub struct Recorded(pub &'static str, pub String);

impl std::fmt::Display for Recorded {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.1)
    }
}

impl std::error::Error for Recorded {}
