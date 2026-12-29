//! Files that are written.

/// A file, to write it. It is empty then, unless it `keeps` what is there.
pub fn open_to(
    path: impl AsRef<std::path::Path>,
    keeps: bool,
) -> std::io::Result<std::io::BufWriter<std::fs::File>> {
    let mut how = std::fs::OpenOptions::new();
    how.create(true).write(true).append(keeps).truncate(!keeps);
    how.open(path).map(std::io::BufWriter::new)
}
