//! The files of a program in one file of Rust, each as a module where its folder says.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::{fs, io};

use crate::backend::rust::Rust;
use crate::cargo::files::module_name;
use crate::cargo::library::Library;
use crate::cargo::messages::Map;
use crate::cargo::Crates;
use crate::diagnostics::Diagnostic;
use crate::lower::forms::{Module, Standard};
use crate::lower::{lower, name};
use crate::source::SourceFile;
use crate::stdlib::ROOT;

/// The first file that defines each standard module in a project.
#[derive(Default)]
pub struct Shared {
    owners: BTreeMap<String, PathBuf>,
    pub library: Library,
}

impl Shared {
    /// Lowers a file, referring to standard modules already written by their Rust paths.
    pub fn forms(
        &mut self,
        file: &SourceFile,
        crates: &mut Crates,
        stands_alone: bool,
    ) -> Result<Module, Vec<Diagnostic>> {
        let mut program = crate::program(file, crates)?;
        let here = Path::new(&file.name);
        let mut shared = BTreeMap::new();

        program.library.retain(|key, _| {
            if let Some(owner) = self.owners.get(key) {
                let path = format!("{}::{ROOT}::{}", relative(here, owner), key.replace('/', "::"));
                shared.insert(key.clone(), Standard::Shared(path));
                return false;
            }

            self.owners.insert(key.clone(), here.to_owned());
            true
        });

        let mut module = lower(&program, file, stands_alone);
        module.library.extend(shared);
        Ok(module)
    }

    /// The Rust of one file among the files of a project.
    pub fn compile(
        &mut self,
        file: &SourceFile,
        crates: &mut Crates,
        stands_alone: bool,
    ) -> Result<Rust, Vec<Diagnostic>> {
        let module = self.forms(file, crates, stands_alone)?;
        let rust = crate::rust(&module, file);
        self.library.add(&rust.text);

        Ok(match stands_alone {
            true => crate::backend::rust::with_comments(rust, file),
            false => rust,
        })
    }
}

/// The Rust path from a file to another file of the same program.
fn relative(here: &Path, owner: &Path) -> String {
    let (here, there) = (parts(here), parts(owner));
    let shared = here.iter().zip(&there).take_while(|(a, b)| a == b).count();
    let up = "super::".repeat(here.len() - shared + 1);
    let down = there[shared..].iter().map(|part| name(part));

    let stem = name(&owner.file_stem().unwrap_or_default().to_string_lossy());
    up + &down.chain([stem]).collect::<Vec<_>>().join("::")
}

/// The Rust of a program.
pub struct Together {
    pub text: String,
    pub map: Map,
    /// For each file `program`, or that with the modules that lead to it.
    pub ways: BTreeMap<PathBuf, String>,
}

/// The modules in a folder.
#[derive(Default)]
struct Folder<'a> {
    files: BTreeMap<String, (&'a Path, &'a Rust)>,
    folders: BTreeMap<String, Folder<'a>>,
}

/// Puts the first file of a program and the others that it needs together. A file alone is the module
/// itself.
pub fn together(first: (&Path, &Rust), others: &[(PathBuf, Rust)]) -> io::Result<Together> {
    let (mut text, mut map) = (String::new(), Map::default());
    if others.is_empty() {
        map.add(&shown(first.0), first.1);
        let ways = BTreeMap::from([(first.0.to_owned(), "program".to_owned())]);
        return Ok(Together { text: first.1.text.clone(), map, ways });
    }

    // The folder that all of them are in.
    let files = || others.iter().map(|(path, rust)| (path.as_path(), rust)).chain([first]);
    let mut shared = parts(first.0);
    for (path, _) in files() {
        let own = parts(path);
        let count = shared.iter().zip(&own).take_while(|(one, other)| one == other).count();
        shared.truncate(count);
    }

    let mut root = Folder::default();
    for (path, rust) in files() {
        let mut folder = &mut root;
        for part in &parts(path)[shared.len()..] {
            folder = folder.folders.entry(part.clone()).or_default();
        }
        folder.files.insert(module_name(path)?, (path, rust));
    }
    write(&root, &mut text, &mut map);

    let mut ways = BTreeMap::new();
    for (path, _) in files() {
        let folders = parts(path);
        let way = folders[shared.len()..].iter().map(|part| name(part));
        let way = std::iter::once("program".to_owned()).chain(way).chain([module_name(path)?]);
        ways.insert(path.to_owned(), way.collect::<Vec<String>>().join("::"));
    }
    Ok(Together { text, map, ways })
}

/// The folders that lead to a file.
fn parts(path: &Path) -> Vec<String> {
    let folders = path.parent().into_iter().flat_map(Path::components);
    let named = folders.filter(|part| !matches!(part, Component::CurDir));
    named.map(|part| part.as_os_str().to_string_lossy().into_owned()).collect()
}

/// Writes a module for each file of a folder, and for each folder in it.
fn write(folder: &Folder, text: &mut String, map: &mut Map) {
    for (own, (path, rust)) in &folder.files {
        *text += &format!("pub mod {own} {{\n{}}}\n", rust.text);
        map.skip();
        map.add(&shown(path), rust);
        map.skip();
    }

    for (part, inner) in &folder.folders {
        *text += &format!("pub mod {} {{\n", name(part));
        map.skip();
        write(inner, text, map);
        *text += "}\n";
        map.skip();
    }
}

/// The path of a file from the root of the disk, for a message.
fn shown(path: &Path) -> String {
    fs::canonicalize(path).unwrap_or(path.to_owned()).display().to_string()
}
