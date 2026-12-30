//! The other files of a program that a file takes names from.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::cargo::files::module_name;
use crate::check::Exports;
use crate::homes::{Lends, Summaries};
use crate::program::{Library, Raised};
use crate::source::SourceFile;
use crate::stdlib;
use crate::syntax::tree::{Import, Origin};

/// What a file offers, and what is needed to call it.
#[derive(Clone)]
pub struct Offered {
    pub exports: Exports,
    pub library: Library,
    /// The types for the errors of its functions that raise several, by the names of these.
    pub sets: BTreeMap<String, String>,
    /// Single errors and alternatives with their exported variant names.
    pub raised: BTreeMap<String, Raised>,
    /// The parameters that stay with whoever calls its functions, by the names of these.
    pub lends: Lends,
    /// What its functions do with what they get, by the names of these.
    pub summaries: Summaries,
}

/// A file in the project or an embedded module.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Location {
    Local(PathBuf),
    Std(String),
}

/// The files that were looked into so far.
#[derive(Default)]
pub struct Files {
    /// The folder that the names of files begin in.
    root: PathBuf,
    /// What is written in files that an editor has open, which may not be on the disk yet.
    pub opened: BTreeMap<PathBuf, String>,
    /// What each file offers, or why it cannot be used.
    offered: BTreeMap<Location, Result<Offered, String>>,
    /// The files that are being looked into, from the first one on.
    open: Vec<Location>,
    /// The files that need each other in a circle.
    circle: Vec<Location>,
    /// Every file that another one takes names from, with its text.
    pub used: Vec<(PathBuf, SourceFile)>,
}

/// Another file: known already, still to be looked into, or not to be had.
pub enum Found {
    Known(Box<Offered>),
    New(Location, SourceFile),
    Missing(String),
}

impl Files {
    /// The files in a folder.
    pub fn below(root: PathBuf) -> Self {
        Self { root, ..Self::default() }
    }

    /// The file that `import`, which stands in `file`, is about.
    pub fn find(&mut self, file: &SourceFile, import: &Import) -> Found {
        let path = match import.origin {
            Origin::Std => {
                let parts: Vec<_> = import.path.iter().map(|part| part.text.as_str()).collect();
                Location::Std(parts.join("/"))
            }
            _ => match path_of(file, import) {
                Ok(path) => Location::Local(path),
                Err(why) => return Found::Missing(why),
            },
        };

        match self.offered.get(&path) {
            Some(Ok(offered)) => return Found::Known(Box::new(offered.clone())),
            Some(Err(why)) => return Found::Missing(why.clone()),
            None => {}
        }

        let same = matches!(&path, Location::Local(one) if one == Path::new(&file.name));
        if self.open.contains(&path) || same {
            let from = self.open.iter().position(|one| *one == path).unwrap_or(0);
            self.circle.extend(self.open[from..].iter().cloned());
            let name = match &path {
                Location::Local(path) => path.display().to_string().replace('\\', "/"),
                Location::Std(key) => format!("std/{key}.crn"),
            };
            return Found::Missing(in_circle(&name));
        }

        self.read(path)
    }

    /// Reads a file from the project or from the compiler.
    fn read(&self, path: Location) -> Found {
        match &path {
            Location::Std(key) => match stdlib::source(key) {
                Some(other) => Found::New(path, other),
                None => {
                    Found::Missing(format!("there is no module `std.{}`", key.replace('/', ".")))
                }
            },
            Location::Local(local) => {
                let name = local.display().to_string().replace('\\', "/");
                if let Err(why) = module_name(local) {
                    return Found::Missing(why.to_string());
                }

                for folder in local.parent().into_iter().flat_map(Path::components) {
                    if folder.as_os_str() == "super" {
                        let why = format!("{name} cannot be in a folder named `super`");
                        return Found::Missing(why);
                    }
                }

                let path_there = self.root.join(local);
                let text = match self.opened.get(&path_there) {
                    Some(text) => Ok(text.clone()),
                    None => fs::read_to_string(path_there),
                };
                match text {
                    Ok(text) => Found::New(path, SourceFile::new(name, &text)),
                    Err(_) => Found::Missing(format!("there is no {name}")),
                }
            }
        }
    }

    /// The standard library module currently being checked, if any.
    pub fn standard(&self) -> Option<&str> {
        match self.open.last()? {
            Location::Std(path) => Some(path),
            Location::Local(_) => None,
        }
    }

    /// Notes that a file is being looked into.
    pub fn begin(&mut self, path: Location) {
        self.open.push(path);
    }

    /// Notes what the file offers that was begun last. Gives why nobody can have it when it is in a circle.
    pub fn end(
        &mut self,
        file: &SourceFile,
        mut offered: Result<Offered, String>,
    ) -> Result<Offered, String> {
        if let Some(path) = self.open.pop() {
            if self.circle.contains(&path) {
                offered = Err(in_circle(&file.name));
            }
            if let Location::Local(local) = &path {
                self.used.push((local.clone(), file.clone()));
            }
            self.offered.insert(path, offered.clone());
        }
        offered
    }
}

/// Says that a file and the one that needs it need each other.
fn in_circle(name: &str) -> String {
    format!("{name} takes names from this one too; put what both need into a third file")
}

/// The path of the file that an import is about.
pub fn path_of(file: &SourceFile, import: &Import) -> Result<PathBuf, String> {
    path_from(Path::new(&file.name), import)
}

/// Resolve a relative import against its containing file.
pub fn path_from(file: &Path, import: &Import) -> Result<PathBuf, String> {
    let Origin::Near(above) = import.origin else {
        return Err("this is no file of the program".to_owned());
    };

    let mut folder = file.parent().unwrap_or(Path::new("")).to_owned();
    for _ in 0..above {
        if !folder.pop() {
            let message = "leads out of the folder that the program is in";
            return Err(format!("this {message}"));
        }
    }
    import.path.iter().for_each(|name| folder.push(&name.text));
    folder.set_extension("crn");
    Ok(folder)
}
