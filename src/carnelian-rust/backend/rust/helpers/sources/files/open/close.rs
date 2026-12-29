//! The end of an open file.

/// Writes what is still waiting, and closes the file.
pub fn close(mut file: impl std::io::Write) -> std::io::Result<()> {
    file.flush()
}
