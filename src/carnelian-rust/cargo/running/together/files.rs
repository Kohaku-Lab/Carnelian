//! The files of a program in one file of Rust, each as a module where its folder says.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{fs, io};

use crate::backend::rust::{with_comments, Rust};
use crate::cargo::files::module_name;
use crate::cargo::library::Library;
use crate::cargo::messages::Map;
use crate::cargo::running::linked::uses;
use crate::cargo::running::together::causes;
use crate::cargo::running::together::exceptions::{in_folders, in_one, Exceptions};
use crate::cargo::running::together::families::{Asks, Families, Records};
use crate::cargo::running::together::owners::{ClassRequests, Modules, Places, Unions};
use crate::cargo::running::together::paths::{norm_path, parts};
use crate::cargo::running::together::settling::Checked;
use crate::cargo::Crates;
use crate::diagnostics::Diagnostic;
use crate::form::rust::Module;
use crate::homes;
use crate::layout::module_name as rust_module;
use crate::program::{Causes, Needs, Program};
use crate::source::SourceFile;
use crate::types::rust::module_item;

/// The shared definitions and requests of a project's files.
#[derive(Default)]
pub struct Shared {
    /// Where the files of several folders find what they share.
    places: Places,
    modules: Modules,
    unions: Unions,
    families: Families,
    asks: Asks,
    records: Records,
    shown: ClassRequests,
    needs: Needs,
    causes: Causes,
    exceptions: Exceptions,
    pub library: Library,
}

impl Shared {
    /// Whether another file needs generated implementations for a class at `path`.
    pub fn asks_of(&self, path: &Path) -> bool {
        let path = norm_path(path);
        self.families.needs(&path) || self.records.needs(&path) || self.shown.needs(&path)
    }

    /// Notes what a checked program asks of the classes of other files.
    pub fn note_program(&mut self, program: &Program, here: &Path) {
        self.unions.note(program, here);
        self.note_traits(program, here);
    }

    /// Notes which classes others are a kind of, as far as a file knows.
    pub fn note_kinds(&mut self, program: &Program, here: &Path) {
        self.families.note(program, here);
    }

    /// Records the traits a file needs from its neighbours.
    pub fn note_traits(&mut self, program: &Program, here: &Path) {
        self.needs.note(program);
        self.families.note(program, here);
        causes::note(&mut self.causes, program, here);
        self.exceptions.note(program, here);
        self.modules.note(program, here);

        self.asks.note(program, here);
        self.records.note(program, here);
        self.shown.note_all(here, &program.shown);
    }

    /// Lets these files ask each other for exceptions: they are written to one file of Rust.
    pub fn compile_in_one<'a>(&mut self, files: impl IntoIterator<Item = &'a Path>) {
        self.exceptions.compile(in_one(files));
    }

    /// Lets these files share what they have and ask each other for exceptions, as far as one of them or its folder
    /// brings the other one along.
    pub fn compile_in_folders<'a>(&mut self, files: impl Iterator<Item = &'a Checked> + Clone) {
        let together = in_folders(files.clone().map(|one| one.path.as_path()));
        let uses = files.map(|one| {
            let uses = uses(&one.file).iter().map(|path| norm_path(path)).collect();
            (norm_path(&one.path), uses)
        });

        self.places = Places::of(uses.collect(), &together);
        self.exceptions.compile(together);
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
        let mut refused = self.asks.refused(program, here);
        refused.extend(self.families.clashes(program, here));
        refused.extend(program.more.iter().map(|one| homes::more(one.span)));
        if !refused.is_empty() {
            return Err(refused);
        }

        program.needs = self.needs.clone();
        program.needs.goes_round |= self.families.is_there();
        causes::share(&mut self.causes, program, here);
        self.exceptions.share(program, here);

        self.families.share(program, here);
        self.asks.share(program, here);
        self.shown.share(&mut program.shown, here);

        for (key, entry) in &mut program.library {
            if program.needs != Needs::default() {
                Arc::make_mut(entry).0.needs = program.needs.clone();
            }
            self.shown.share_std(key, entry, |p| &mut p.shown);
        }
        let shared = self.modules.share(program, here, &self.places)?;
        self.records.share(program, here);

        let mut module = crate::backend::python::module(program, file, stands_alone);
        self.modules.share_contexts(&mut module, here, &self.places)?;
        self.unions.share(program, &mut module, here, &self.places)?;
        module.library.extend(shared);

        let module = module.complete()?;
        self.modules.wrote(program, here);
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
            true => with_comments(rust, file),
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

/// Writes a module for each file of a folder, and for each folder in it.
fn write(folder: &Folder, text: &mut String, map: &mut Map) {
    for (own, (path, rust)) in &folder.files {
        *text += &format!("{} {{\n{}", module_item(own), rust.text);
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
        *text += &format!("{} {{\n", module_item(&rust_module(part)));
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
