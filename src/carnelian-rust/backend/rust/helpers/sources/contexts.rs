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
#[allow(dead_code)]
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
#[allow(dead_code)]
pub fn io_previous(error: &std::io::Error) -> &[Prior] {
    let closing = error.get_ref().and_then(|e| e.downcast_ref::<Closing>());
    closing.map_or(&[], |e| e.earlier.as_slice())
}

/// The error of a writer, with its previous errors and those of the other branches.
#[allow(dead_code)]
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

/// The value a manager sees and the history retained if closing fails.
pub trait Pending {
    /// The error as others see it.
    fn error(&self) -> &dyn std::error::Error;
    /// The error itself, and those that came before it.
    fn history(self) -> Vec<Prior>;
}

/// A cleanup error that can take a portable history.
pub trait Cleanup {
    /// The same error, after those of `history`.
    fn earlier(self, history: Vec<Prior>) -> Self;
}

impl Pending for std::io::Error {
    fn error(&self) -> &dyn std::error::Error { self }
    fn history(self) -> Vec<Prior> {
        let mut previous = io_previous(&self).to_vec();
        previous.insert(0, std::sync::Arc::new(self));
        previous
    }
}

impl Cleanup for std::io::Error {
    fn earlier(self, history: Vec<Prior>) -> Self { io_failed(self, history, false) }
}

/// A failed cleanup supersedes but does not discard the pending failure.
#[allow(dead_code)]
pub fn during<C: Cleanup>(closing: C, previous: impl Pending) -> C {
    closing.earlier(previous.history())
}

/// Closes a completed result before resuming the original transfer.
#[allow(dead_code)]
pub fn closed<T, E, U, C>(left: Result<T, E>, close: impl FnOnce(bool, Option<&dyn std::error::Error>) -> Result<U, C>) -> Result<T, E>
where E: Pending + From<C>, C: Cleanup {
    let error = left.as_ref().err().map(Pending::error);
    match close(error.is_some(), error) {
        Ok(_) => left,
        Err(closing) => Err(match left {
            Ok(_) => closing,
            Err(earlier) => during(closing, earlier),
        }.into()),
    }
}
