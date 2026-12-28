//! Files that are written again and again.

use std::path::Path;
use std::{fs, io};

/// Writes a file, unless it says that already. Cargo builds again what is newer than before.
pub fn renew(path: &Path, text: &str) -> io::Result<()> {
    match fs::read_to_string(path) {
        Ok(there) if there == text => Ok(()),
        _ => {
            path.parent().map_or(Ok(()), fs::create_dir_all)?;
            fs::write(path, text)
        }
    }
}
