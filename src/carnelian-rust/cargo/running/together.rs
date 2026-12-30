//! The files of a program in one file of Rust, each as a module where its folder says.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{self, Component, Path, PathBuf};
use std::sync::Arc;
use std::{fs, io};

use crate::backend::rust::Rust;
use crate::cargo::files::module_name;
use crate::cargo::library::Library;
use crate::cargo::messages::Map;
use crate::cargo::Crates;
use crate::diagnostics::Diagnostic;
use crate::lower::forms::{Module, Standard};
use crate::lower::{lower, module_name as rust_module};
use crate::program::{is_public, Program};
use crate::source::SourceFile;
use crate::stdlib::ROOT;
use crate::types::short;

/// The first file that defines each standard module in a project, and cross-file `any` traits needed.
#[derive(Default)]
pub struct Shared {
    owners: BTreeMap<String, PathBuf>,
    unions: super::owners::Owners,
    any_needed: BTreeMap<PathBuf, BTreeSet<String>>,
    records: super::owners::Records,
    std_any_needed: BTreeMap<String, BTreeSet<String>>,
    tests_types: bool,
    pub library: Library,
}

impl Shared {
    /// Whether another file needs generated implementations for a class at `path`.
    pub fn needs_any(&self, path: &Path) -> bool {
        let path = norm_path(path);
        self.any_needed.contains_key(&path) || self.records.needs(&path)
    }

    /// Notes foreign ancestor and `any` classes that a checked program needs traits for.
    pub fn note_program(&mut self, program: &Program, here: &Path) {
        self.unions.note(program, here);
        self.note_traits(program, here);
    }

    /// Records the traits a file needs from its neighbours.
    pub fn note_traits(&mut self, program: &Program, here: &Path) {
        self.tests_types |=
            program.tests_types || program.library.values().any(|p| p.0.tests_types);

        self.records.note(program, here);
        let all = || program.classes.iter().chain(&program.others);
        for class in all() {
            let mut parent = class.parent.as_deref();
            while let Some(name) = parent {
                if name.contains("::") && is_public(short(name)) {
                    self.note_any(here, name);
                }
                parent = all().find(|one| one.name == name).and_then(|one| one.parent.as_deref());
            }
        }

        for name in &program.any_classes {
            if name.contains("::") && is_public(short(name)) {
                self.note_any(here, name);
            }
        }
    }

    /// Maps a qualified foreign class path to its defining file or standard module.
    fn note_any(&mut self, here: &Path, full: &str) {
        if let Some(rest) = full.strip_prefix(&format!("{ROOT}::")) {
            if let Some((module, class)) = rest.rsplit_once("::") {
                let key = module.replace("::", "/");
                self.std_any_needed.entry(key).or_default().insert(class.to_owned());
            }
            return;
        }
        if let Some((path, class)) = resolve_near(here, full) {
            self.any_needed.entry(path).or_default().insert(class);
        }
    }

    /// Lowers a checked program, referring to shared standard modules by their Rust paths.
    pub fn lower_module(
        &mut self,
        program: &mut Program,
        file: &SourceFile,
        stands_alone: bool,
    ) -> Module {
        let here = Path::new(&file.name);
        self.note_program(program, here);
        program.tests_types = self.tests_types;
        if let Some(extra) = self.any_needed.get(&norm_path(here)) {
            program.any_classes.extend(extra.iter().cloned());
        }

        let mut shared = BTreeMap::new();
        for (key, entry) in &mut program.library {
            if self.tests_types {
                Arc::make_mut(entry).0.tests_types = true;
            }
            if let Some(extra) = self.std_any_needed.get(key) {
                Arc::make_mut(entry).0.any_classes.extend(extra.iter().cloned());
            }
        }

        program.library.retain(|key, _| {
            if let Some(owner) = self.owners.get(key) {
                let path = format!("{}::{ROOT}::{}", relative(here, owner), key.replace('/', "::"));
                shared.insert(key.clone(), Standard::Shared(path));
                return false;
            }

            self.owners.insert(key.clone(), here.to_owned());
            true
        });

        self.records.share(program, here);
        let mut module = lower(program, file, stands_alone);
        self.unions.share(program, &mut module, here);
        module.library.extend(shared);
        module
    }

    /// Lowers and prints a checked program to Rust.
    pub fn lower_compile(
        &mut self,
        program: &mut Program,
        file: &SourceFile,
        stands_alone: bool,
    ) -> Rust {
        let module = self.lower_module(program, file, stands_alone);
        let rust = crate::rust(&module, file);
        self.library.add(&rust.text);

        match stands_alone {
            true => crate::backend::rust::with_comments(rust, file),
            false => rust,
        }
    }

    /// Lowers a file, referring to standard modules already written by their Rust paths.
    pub fn forms(
        &mut self,
        file: &SourceFile,
        crates: &mut Crates,
        stands_alone: bool,
    ) -> Result<Module, Vec<Diagnostic>> {
        let mut program = crate::program(file, crates)?;
        Ok(self.lower_module(&mut program, file, stands_alone))
    }

    /// The Rust of one file among the files of a project.
    pub fn compile(
        &mut self,
        file: &SourceFile,
        crates: &mut Crates,
        stands_alone: bool,
    ) -> Result<Rust, Vec<Diagnostic>> {
        let mut program = crate::program(file, crates)?;
        Ok(self.lower_compile(&mut program, file, stands_alone))
    }
}

/// Resolves a `super::...::Class` path relative to `here` into its normalized `.crn` path and class name.
pub(super) fn resolve_near(here: &Path, full: &str) -> Option<(PathBuf, String)> {
    let parts: Vec<&str> = full.split("::").collect();
    let (&class, module) = parts.split_last()?;
    let ups = module.iter().take_while(|part| **part == "super").count();
    if ups == 0 || ups == module.len() {
        return None;
    }

    let mut folder = here.parent().unwrap_or(Path::new("")).to_owned();
    for _ in 0..(ups - 1) {
        if !folder.pop() {
            folder.push("..");
        }
    }

    for part in &module[ups..] {
        folder.push(part);
    }
    folder.set_extension("crn");
    Some((norm_path(&folder), class.to_owned()))
}

/// The whole path of a file without `.` and `..`, so that every way to write it gives the same.
pub(super) fn norm_path(path: &Path) -> PathBuf {
    let whole = path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let mut out = PathBuf::new();

    for part in whole.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other),
        }
    }
    out
}

/// The Rust path from a file to another file of the same program.
pub(super) fn relative(here: &Path, owner: &Path) -> String {
    let (here, there) = (parts(here), parts(owner));
    let shared = here.iter().zip(&there).take_while(|(a, b)| a == b).count();
    let up = "super::".repeat(here.len() - shared + 1);
    let down = there[shared..].iter().map(|part| rust_module(part));

    let stem = rust_module(&owner.file_stem().unwrap_or_default().to_string_lossy());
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

/// Combines the program and the files it imports.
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
        let way = folders[shared.len()..].iter().map(|part| rust_module(part));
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
        *text += &format!("pub mod {} {{\n", rust_module(part));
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
