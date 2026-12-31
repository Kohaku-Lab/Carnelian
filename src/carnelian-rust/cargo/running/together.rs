//! The files of a program in one file of Rust, each as a module where its folder says.

use std::collections::BTreeMap;
use std::path::{self, Component, Path, PathBuf};
use std::sync::Arc;
use std::{fs, io};

use crate::backend::rust::Rust;
use crate::cargo::files::module_name;
use crate::cargo::library::Library;
use crate::cargo::messages::Map;
use crate::cargo::Crates;
use crate::diagnostics::Diagnostic;
use crate::form::rust::{Module, Standard};
use crate::layout::module_name as rust_module;
use crate::program::{is_public, Needs, Program};
use crate::source::SourceFile;
use crate::stdlib::ROOT;
use crate::types::short;

/// The shared definitions and requests of a project's files.
#[derive(Default)]
pub struct Shared {
    owners: BTreeMap<String, PathBuf>,
    context_owner: Option<PathBuf>,
    unions: super::owners::Owners,
    any: super::owners::ClassRequests,
    records: super::owners::Records,
    shown: super::owners::ClassRequests,
    needs: Needs,
    causes: crate::program::Causes,
    pub library: Library,
}

impl Shared {
    /// Whether another file needs generated implementations for a class at `path`.
    pub fn needs_any(&self, path: &Path) -> bool {
        let path = norm_path(path);
        self.any.needs(&path) || self.records.needs(&path) || self.shown.needs(&path)
    }

    /// Notes foreign ancestor and `any` classes that a checked program needs traits for.
    pub fn note_program(&mut self, program: &Program, here: &Path) {
        self.unions.note(program, here);
        self.note_traits(program, here);
    }

    /// Records the traits a file needs from its neighbours.
    pub fn note_traits(&mut self, program: &Program, here: &Path) {
        self.needs.note(program);
        super::causes::note(&mut self.causes, program, here);

        self.records.note(program, here);
        self.shown.note_all(here, &program.shown);

        let all = program.classes.iter().chain(&program.others);
        let parents = all.filter_map(|class| class.parent.as_ref());
        for name in parents.chain(&program.any_classes) {
            if name.contains("::") && is_public(short(name)) {
                self.any.note_one(here, name);
            }
        }
    }

    /// Lowers a checked program, referring to shared standard modules by their Rust paths.
    pub fn lower_module(
        &mut self,
        program: &mut Program,
        file: &SourceFile,
        stands_alone: bool,
    ) -> Result<Module, Vec<Diagnostic>> {
        let here = Path::new(&file.name);
        self.note_program(program, here);
        program.needs = self.needs.clone();
        super::causes::share(&mut self.causes, program, here);
        self.any.share(&mut program.any_classes, here);
        for class in program.classes.iter().chain(&program.others) {
            if let Some(name) =
                class.parent.as_ref().filter(|n| n.contains("::") && is_public(short(n)))
            {
                program.any_classes.insert(name.clone());
            }
        }

        self.shown.share(&mut program.shown, here);

        let mut shared = BTreeMap::new();
        for (key, entry) in &mut program.library {
            if self.needs != Needs::default() {
                Arc::make_mut(entry).0.needs = self.needs.clone();
            }
            self.any.share_std(key, entry, |p| &mut p.any_classes);
            self.shown.share_std(key, entry, |p| &mut p.shown);
        }

        program.library.retain(|key, _| {
            if let Some(owner) = self.owners.get(key) {
                let path = format!("{}::{ROOT}::{}", relative(here, owner), key.replace('/', "::"));
                shared.insert(key.clone(), Standard::Shared(path));
                return false;
            }

            true
        });

        self.records.share(program, here);
        let mut module = crate::backend::python::module(program, file, stands_alone);
        if module.needs.contexts {
            let owner = self.context_owner.get_or_insert_with(|| here.to_owned());
            module.context_owner = (owner != here).then(|| relative(here, owner));
        }
        self.unions.share(program, &mut module, here);
        module.library.extend(shared);
        let module = module.complete()?;
        self.owners.extend(program.library.keys().map(|key| (key.clone(), here.to_owned())));
        Ok(module)
    }

    /// Lowers and prints a checked program to Rust.
    pub fn lower_compile(
        &mut self,
        program: &mut Program,
        file: &SourceFile,
        stands_alone: bool,
    ) -> Result<Rust, Vec<Diagnostic>> {
        let module = self.lower_module(program, file, stands_alone)?;
        let rust = crate::rust(&module, file);
        self.library.add(&rust.text);

        Ok(match stands_alone {
            true => crate::backend::rust::with_comments(rust, file),
            false => rust,
        })
    }

    /// Lowers a file, referring to standard modules already written by their Rust paths.
    pub fn forms(
        &mut self,
        file: &SourceFile,
        crates: &mut Crates,
        stands_alone: bool,
    ) -> Result<Module, Vec<Diagnostic>> {
        let mut program = crate::program(file, crates)?;
        self.lower_module(&mut program, file, stands_alone)
    }

    /// The Rust of one file among the files of a project.
    pub fn compile(
        &mut self,
        file: &SourceFile,
        crates: &mut Crates,
        stands_alone: bool,
    ) -> Result<Rust, Vec<Diagnostic>> {
        let mut program = crate::program(file, crates)?;
        self.lower_compile(&mut program, file, stands_alone)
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
        *text += &format!("pub mod {own} {{\n{}", rust.text);
        map.skip();
        map.add(&shown(path), rust);
        if let Some(inner) = folder.folders.get(own.trim_start_matches("r#")) {
            write(inner, text, map);
        }
        *text += "}\n";
        map.skip();
    }

    for (part, inner) in &folder.folders {
        if folder.files.contains_key(&rust_module(part)) {
            continue;
        }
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
