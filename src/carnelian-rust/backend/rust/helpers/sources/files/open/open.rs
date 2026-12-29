//! Files that are read.

/// A file, to read it.
pub fn open(path: impl AsRef<std::path::Path>) -> std::io::Result<std::io::BufReader<std::fs::File>> {
    std::fs::File::open(path).map(std::io::BufReader::new)
}
