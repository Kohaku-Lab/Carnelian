//! An earlier local error stored in a portable IO error.

/// The recorded class name and message of an error that cannot cross a thread boundary.
pub struct Recorded(pub &'static str, pub String);

impl std::fmt::Display for Recorded {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.1)
    }
}

impl std::fmt::Debug for Recorded {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "{}({:?})", self.0, self.1)
    }
}

impl std::error::Error for Recorded {}
