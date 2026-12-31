//! The files of a program in one file of Rust, each as a module where its folder says.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{fs, io};

use crate::backend::rust::{with_comments, Rust};
use crate::cargo::files::module_name;
use crate::cargo::library::Library;
use crate::cargo::messages::Map;
use crate::cargo::running::together::causes;
use crate::cargo::running::together::owners::{ClassRequests, Owners, Records};
use crate::cargo::running::together::paths::{norm_path, parts, relative};
use crate::cargo::Crates;
use crate::diagnostics::Diagnostic;
use crate::form::rust::{Module, Standard};
use crate::layout::module_name as rust_module;
use crate::program::{is_public, Causes, Needs, Program};
use crate::source::SourceFile;
use crate::stdlib::ROOT;
use crate::types::short;

/// The shared definitions and requests of a project's files.
#[derive(Default)]
pub struct Shared {
    owners: BTreeMap<String, PathBuf>,
    context_owner: Option<PathBuf>,
    unions: Owners,
    any: ClassRequests,
    /// The classes that others are a kind of.
    parents: ClassRequests,
    /// For each trait that Rust derives the classes whose part in others needs it.
    derived: BTreeMap<String, ClassRequests>,
    records: Records,
    shown: ClassRequests,
    needs: Needs,
    causes: Causes,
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

    /// Notes which classes others are a kind of, as far as a file knows. An error is a value of its own.
    pub fn note_kinds(&mut self, program: &Program, here: &Path) {
        for class in program.classes.iter().chain(&program.others).filter(|one| !one.is_error) {
            if let Some(parent) = &class.parent {
                self.parents.note_named(here, parent);
            }
        }
        self.note_derived(program, here);
    }

    /// Notes what the classes above another one have to derive for it.
    fn note_derived(&mut self, program: &Program, here: &Path) {
        let all = || program.classes.iter().chain(&program.others);
        let parent = |of: &str| all().find(|one| one.name.path == of)?.parent.as_deref();

        for class in program.classes.iter().filter(|one| !one.is_error) {
            for above in std::iter::successors(class.parent.as_deref(), |of| parent(of)) {
                for name in &class.derives {
                    let wanted = self.derived.entry(name.clone()).or_default();
                    wanted.note_named(here, above);
                }
            }
        }
    }

    /// Tells a program which of the classes that it knows have others below them somewhere in the project.
    fn share_kinds(&self, program: &mut Program, here: &Path) {
        let all = program.classes.iter().chain(&program.others).map(|one| &one.name.path);
        let found = all.filter(|name| self.parents.has(here, name)).cloned().collect();
        program.parents = found;

        for (name, wanted) in &self.derived {
            let mut all = program.classes.iter_mut().chain(&mut program.others);
            while let Some(class) = all.find(|one| wanted.has(here, &one.name.path)) {
                if !class.derives.contains(name) {
                    class.derives.push(name.clone());
                }
            }
        }

        for (key, entry) in &mut program.library {
            let all = entry.0.classes.iter().map(|one| &one.name.path);
            let found: BTreeSet<String> =
                all.filter(|name| self.parents.has_std(key, name)).cloned().collect();
            if found != entry.0.parents {
                Arc::make_mut(entry).0.parents = found;
            }
        }
    }

    /// Records the traits a file needs from its neighbours.
    pub fn note_traits(&mut self, program: &Program, here: &Path) {
        self.needs.note(program);
        self.note_kinds(program, here);
        causes::note(&mut self.causes, program, here);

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
        causes::share(&mut self.causes, program, here);

        self.share_kinds(program, here);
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
