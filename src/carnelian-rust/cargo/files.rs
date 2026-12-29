//! Files of a project.

use std::path::{Path, PathBuf};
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

/// The files with this ending in a folder and below it, in order. Folders of cargo and git, and other
/// projects, are left out.
pub fn below(folder: &Path, ending: &str) -> io::Result<Vec<PathBuf>> {
    let mut paths: Vec<PathBuf> =
        fs::read_dir(folder)?.map(|one| Ok(one?.path())).collect::<io::Result<_>>()?;
    paths.sort();

    let mut found = Vec::new();
    for path in paths {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if !path.is_dir() {
            found.extend(path.extension().is_some_and(|end| end == ending).then_some(path));
            continue;
        }

        let is_own = name != "target" && !name.starts_with('.');
        if is_own && !path.join("Cargo.toml").exists() {
            found.extend(below(&path, ending)?);
        }
    }
    Ok(found)
}

/// The name of the module for a file.
pub fn module_name(path: &Path) -> io::Result<String> {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let is_letter = |one: char| one.is_alphanumeric() || one == '_';

    if name == "super"
        || name.starts_with(|one: char| one.is_numeric())
        || !name.chars().all(is_letter)
    {
        let message = format!("{} cannot be the name of a module", path.display());
        return Err(io::Error::new(io::ErrorKind::InvalidInput, message));
    }
    Ok(crate::lower::module_name(&name))
}
