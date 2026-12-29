//! The other files of a program that a file takes names from.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::cargo::files::module_name;
use crate::check::Exports;
use crate::source::SourceFile;
use crate::syntax::tree::{Import, Origin};

/// What a file offers, and what is needed to call it.
#[derive(Clone)]
pub struct Offered {
    pub exports: Exports,
    /// The types for the errors of its functions that raise several, by the names of these.
    pub sets: BTreeMap<String, String>,
}

/// The files that were looked into so far.
#[derive(Default)]
pub struct Files {
    /// The folder that the names of files begin in.
    root: PathBuf,
    /// What each file offers, or why it cannot be used.
    offered: BTreeMap<PathBuf, Result<Offered, String>>,
    /// The files that are being looked into, from the first one on.
    open: Vec<PathBuf>,
    /// The files that need each other in a circle.
    circle: Vec<PathBuf>,
    /// Every file that another one takes names from, with its text.
    pub used: Vec<(PathBuf, SourceFile)>,
}

/// Another file: known already, still to be looked into, or not to be had.
pub enum Found {
    Known(Box<Offered>),
    New(PathBuf, SourceFile),
    Missing(String),
}

impl Files {
    /// The files in a folder.
    pub fn below(root: PathBuf) -> Self {
        Self { root, ..Self::default() }
    }

    /// The file that `import`, which stands in `file`, is about.
    pub fn find(&mut self, file: &SourceFile, import: &Import) -> Found {
        let path = match path_of(file, import) {
            Ok(path) => path,
            Err(why) => return Found::Missing(why),
        };
        let name = path.display().to_string().replace('\\', "/");

        match self.offered.get(&path) {
            Some(Ok(offered)) => return Found::Known(Box::new(offered.clone())),
            Some(Err(why)) => return Found::Missing(why.clone()),
            None => {}
        }

        if self.open.contains(&path) || path == Path::new(&file.name) {
            let from = self.open.iter().position(|one| *one == path).unwrap_or(0);
            self.circle.extend(self.open[from..].iter().cloned());
            return Found::Missing(in_circle(&name));
        }
        if let Err(why) = module_name(&path) {
            return Found::Missing(why.to_string());
        }

        match fs::read_to_string(self.root.join(&path)) {
            Ok(text) => Found::New(path, SourceFile::new(name, &text)),
            Err(_) => Found::Missing(format!("there is no {name}")),
        }
    }

    /// Notes that a file is being looked into.
    pub fn begin(&mut self, path: &Path) {
        self.open.push(path.to_owned());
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
            self.used.push((path.clone(), file.clone()));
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
fn path_of(file: &SourceFile, import: &Import) -> Result<PathBuf, String> {
    let Origin::Near(above) = import.origin else {
        return Err("this is no file of the program".to_owned());
    };

    let mut folder = Path::new(&file.name).parent().unwrap_or(Path::new("")).to_owned();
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
