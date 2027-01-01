//! The files that belong into one extension module.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::cargo::files::below;
use crate::cargo::near::path_of;
use crate::source::SourceFile;
use crate::syntax;
use crate::syntax::tree::Origin;

/// A file that takes names from another one here, or gives it some.
pub struct Linked {
    pub path: PathBuf,
    pub file: SourceFile,
    /// Whether the first file cannot do without it.
    pub is_needed: bool,
    /// The files that it takes names from.
    pub uses: BTreeSet<PathBuf>,
}

/// A file, and the others that it takes names from.
type Read = (SourceFile, BTreeSet<PathBuf>);

/// The file at `first` with all that take names from each other, in order. They are looked for below `root`, or
/// else in the folder of the file.
pub fn linked(first: &Path, root: Option<&Path>) -> io::Result<Vec<Linked>> {
    let beside = match root {
        Some(root) => below(root, "crn")?,
        None => beside(first)?,
    };

    // What each takes names from, which can be a file somewhere else.
    let mut all: BTreeMap<PathBuf, Read> = BTreeMap::new();
    all.insert(first.to_owned(), read(first)?);

    let mut open: Vec<PathBuf> = beside;
    open.extend(all[first].1.iter().cloned());
    while let Some(path) = open.pop() {
        if all.contains_key(&path) {
            continue;
        }
        if let Ok(read) = read(&path) {
            open.extend(read.1.iter().cloned());
            all.insert(path, read);
        }
    }

    let needed = reached(first, |path| all[path].1.iter().cloned().collect(), &all);
    let near = |path: &Path| -> Vec<PathBuf> {
        let users = all.iter().filter(|(_, (_, uses))| uses.contains(path));
        users.map(|(user, _)| user.clone()).chain(all[path].1.iter().cloned()).collect()
    };
    let linked = reached(first, near, &all);

    let all = all.into_iter().filter(|(path, _)| linked.contains(path));
    let made =
        |(path, (file, uses))| Linked { is_needed: needed.contains(&path), path, file, uses };
    Ok(all.map(made).collect())
}

/// Every file that some steps lead to.
fn reached(
    first: &Path,
    near: impl Fn(&Path) -> Vec<PathBuf>,
    all: &BTreeMap<PathBuf, Read>,
) -> BTreeSet<PathBuf> {
    let mut found = BTreeSet::from([first.to_owned()]);
    let mut open = vec![first.to_owned()];

    while let Some(path) = open.pop() {
        for next in near(&path) {
            if all.contains_key(&next) && found.insert(next.clone()) {
                open.push(next);
            }
        }
    }
    found
}

/// The `.crn` files in the folder of a file.
fn beside(file: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = fs::read_dir(file.parent().unwrap_or(Path::new("")))?;
    let paths = entries.map(|entry| Ok(entry?.path())).collect::<io::Result<Vec<_>>>()?;
    Ok(paths.into_iter().filter(|path| path.extension().is_some_and(|end| end == "crn")).collect())
}

/// Reads a file. Mistakes in it are of no interest here.
fn read(path: &Path) -> io::Result<Read> {
    let name = path.to_string_lossy().replace('\\', "/");
    let file = SourceFile::new(name, &fs::read_to_string(path)?);
    let uses = uses(&file);
    Ok((file, uses))
}

/// The files that one takes names from.
pub fn uses(file: &SourceFile) -> BTreeSet<PathBuf> {
    let (module, _) = syntax::parse(file);
    let imports = module.imports.iter().filter(|one| matches!(one.origin, Origin::Near(_)));
    imports.filter_map(|one| path_of(file, one).ok()).collect()
}
