//! Stream a successful response to a file before replacing the destination.

use std::io::{self, Read, Write};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use tempfile::Builder;

use super::client::{request, Error, Timeout};
use crate::Dict;

/// A network failure or a problem writing the local file.
pub enum DownloadError {
    Http(Error),
    File(io::Error),
}

/// Writes a GET response beside its destination and commits it at end of input.
pub fn download(
    url: &str,
    path: &str,
    headers: Option<&Dict<String, String>>,
    timeout: f64,
) -> Result<(), DownloadError> {
    let mut reply = request(url, headers, Timeout::PerRead(timeout), true, None)
        .map_err(DownloadError::Http)?;

    let folder = Path::new(path).parent().unwrap_or(Path::new("."));
    let builder = &mut Builder::new();
    #[cfg(unix)]
    builder.permissions(std::fs::Permissions::from_mode(0o666));
    let mut file = builder.tempfile_in(folder).map_err(DownloadError::File)?;
    let mut buffer = [0; 32 * 1024];

    let mut reader = reply.raw.body_mut().as_reader();
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => file.write_all(&buffer[..n]).map_err(DownloadError::File)?,
            Err(error) => return Err(DownloadError::Http(reply.failed(error))),
        }
    }
    file.persist(path).map_err(|e| DownloadError::File(e.error))?;
    Ok(())
}
