//! Building files as an extension module, for a program of Python that imports them.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::backend::rust::Rust;
use crate::cargo::crates::{needs_project, Crates, ONLY_THERE};
use crate::cargo::running::linked::{linked, Linked};
use crate::cargo::running::project::{Makes, Project};
use crate::cargo::running::together::{settle, together, Checked, Shared, Together};
use crate::diagnostics::{render, Diagnostic};

/// An extension module.
pub struct Extension {
    pub library: PathBuf,
    pub name: String,
    /// The files that Python may import, each with the name of its module in this one.
    pub parts: Vec<(PathBuf, String)>,
}

/// The Rust of a file, and whether Python may use something of it.
struct Made {
    path: PathBuf,
    rust: Rust,
    is_open: bool,
    /// What it says that it is for.
    doc: Option<String>,
}

/// What a file is in the library.
struct Part {
    path: PathBuf,
    name: String,
    doc: Option<String>,
}

/// Builds the file at `path` with those that take names from it or give it some, unless that was done. They are
/// looked for below `root`, or else in its folder. Gives what is wrong as a text.
pub fn extension(path: &Path, root: Option<&Path>, python: &str) -> Result<Extension, String> {
    let mut crates = Crates::near(&path.to_string_lossy());
    let made = rust_of(path, root, &mut crates, &mut BTreeSet::new())?;

    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if !made.iter().any(|one| one.path == path && one.is_open) {
        let write = "`export name to python`";
        return Err(format!("{name} has nothing for Python; a line such as {write} says what"));
    }

    build(made, &crates, Some(python), true, None)
        .map_err(|why| format!("cannot build {name}: {why}"))?
}

/// A closed group of translated Python functions, with no discovery of sibling modules or crates.
/// Without a Python executable, only compute the cache location; do not run Cargo.
pub fn specialization(
    source: &str,
    python: Option<&str>,
    rejected: Option<(u64, u128)>,
) -> Result<Extension, String> {
    let path = std::env::temp_dir().join("carnelian-run").join("specialization.crn");
    let file = crate::source::SourceFile::new(path.to_string_lossy(), source);
    let (tokens, _) = crate::syntax::lex(source);
    if tokens.iter().any(|token| matches!(token.kind, crate::syntax::Kind::Rust(_))) {
        return Err("a Python specialization cannot contain inline Rust".into());
    }
    let (tree, _) = crate::syntax::parse(&file);
    if !tree.imports.is_empty() {
        return Err("a Python specialization cannot import other files".into());
    }

    let mut crates = Crates::python();
    let module = crate::forms(&file, &mut crates).map_err(|problems| {
        problems.iter().map(|why| render(why, &file)).collect::<Vec<_>>().join("\n")
    })?;
    if !module.python.as_ref().is_some_and(|one| !one.is_hidden) {
        return Err("a Python specialization needs an exported function".into());
    }
    let rust = crate::rust(&module, &file);
    let made = Made { path, rust, is_open: true, doc: module.doc };
    build(vec![made], &crates, python, false, rejected).map_err(|why| why.to_string())?
}

/// The Rust of all files that belong together. One that this file does not need may be wrong, and is `left_out` with
/// those that use it.
fn rust_of(
    path: &Path,
    root: Option<&Path>,
    crates: &mut Crates,
    left_out: &mut BTreeSet<PathBuf>,
) -> Result<Vec<Made>, String> {
    let all = linked(path, root).map_err(|why| format!("cannot read {}: {why}", path.display()))?;
    let uses: Vec<_> = all.iter().map(|one| (one.path.clone(), one.uses.clone())).collect();
    let (mut shared, mut wrong) = (Shared::default(), String::new());

    let mut checked = read(all, crates, left_out, &mut wrong)?;
    checked.iter().for_each(|(one, ready)| shared.note_program(&ready.program, &one.path));
    let noted: Vec<PathBuf> = checked.iter().map(|(one, _)| one.path.clone()).collect();

    let mut all: Vec<_> = checked.iter_mut().map(|(_, ready)| ready).collect();
    for (at, found) in settle(&mut all, false) {
        refuse(&checked[at].0, &found, left_out, &mut wrong);
    }

    // Without such a file there may be nothing wrong with the others.
    if wrong.is_empty() && noted.iter().any(|path| left_out.contains(path)) {
        users_too(&uses, left_out);
        return rust_of(path, root, crates, left_out);
    }

    shared.compile_in_one(noted.iter().map(PathBuf::as_path));
    let mut made = Vec::new();
    for (one, ready) in checked {
        match lowered(&one, ready, &mut shared) {
            Ok(one) => made.push(one),
            Err(found) => refuse(&one, &found, left_out, &mut wrong),
        }
    }
    if !wrong.is_empty() {
        return Err(format!("this is wrong:\n\n{}", wrong.trim_end()));
    }

    // The others may name what such a file would have had.
    users_too(&uses, left_out);
    match noted.iter().any(|path| left_out.contains(path)) {
        true => rust_of(path, root, crates, left_out),
        false => Ok(made),
    }
}

/// Checks these files. What is wrong with one that is needed is added, and any other goes to those `left_out`.
fn read(
    all: Vec<Linked>,
    crates: &mut Crates,
    left_out: &mut BTreeSet<PathBuf>,
    wrong: &mut String,
) -> Result<Vec<(Linked, Checked)>, String> {
    let mut checked = Vec::new();
    for one in all {
        if left_out.contains(&one.path) {
            continue;
        }
        if needs_project(&one.file) {
            if one.is_needed {
                return Err(format!("{}: {ONLY_THERE}", one.file.name));
            }
            left_out.insert(one.path);
            continue;
        }

        match Checked::read(&one.path, &one.file, crates) {
            Ok(ready) => checked.push((one, ready)),
            Err(found) => refuse(&one, &found, left_out, wrong),
        }
    }
    Ok(checked)
}

/// Says what is wrong with a file that is needed. Any other goes to those `left_out`.
fn refuse(
    one: &Linked,
    found: &[Diagnostic],
    left_out: &mut BTreeSet<PathBuf>,
    wrong: &mut String,
) {
    if one.is_needed {
        wrong.extend(found.iter().map(|why| format!("{}\n", render(why, &one.file))));
    } else {
        left_out.insert(one.path.clone());
    }
}

/// Adds each file that uses one of those `left_out`, over any number of files between them.
fn users_too(uses: &[(PathBuf, BTreeSet<PathBuf>)], left_out: &mut BTreeSet<PathBuf>) {
    loop {
        let is_user = |(path, uses): &&(PathBuf, BTreeSet<PathBuf>)| {
            !left_out.contains(path) && !uses.is_disjoint(left_out)
        };
        let Some((path, _)) = uses.iter().find(is_user) else { return };
        left_out.insert(path.clone());
    }
}

/// The Rust of one of them, or what is wrong with it.
fn lowered(one: &Linked, mut ready: Checked, shared: &mut Shared) -> Result<Made, Vec<Diagnostic>> {
    let module = shared.lower_module(&mut ready.program, &one.file, false)?;
    let rust = crate::rust(&module, &one.file);
    let is_open = module.python.is_some_and(|one| !one.is_hidden);
    Ok(Made { path: one.path.clone(), rust, is_open, doc: module.doc })
}

/// Locates the extension and, with an interpreter, builds the Rust on a cache miss.
fn build(
    made: Vec<Made>,
    crates: &Crates,
    python: Option<&str>,
    symbols: bool,
    rejected: Option<(u64, u128)>,
) -> io::Result<Result<Extension, String>> {
    let open = made.iter().filter(|one| one.is_open).enumerate();
    let parts: Vec<Part> = open
        .map(|(at, one)| Part {
            path: one.path.clone(),
            name: format!("part{at}"),
            doc: one.doc.clone(),
        })
        .collect();
    let paths: Vec<PathBuf> = made.iter().map(|one| one.path.clone()).collect();
    let mut files = made.into_iter().map(|one| (one.path, one.rust));
    let (first, rust) = files.next().ok_or(io::ErrorKind::InvalidInput)?;
    let all = together((&first, &rust), &files.collect::<Vec<_>>())?;

    // Another program may import the same at the same time.
    let project = Project::of(&paths, Makes::Extension, crates);
    let lock = project.lock()?;
    let stamp = project.write(&all, &entry(&project.name, &all, &parts), &crates.needs())?;

    let ending = if cfg!(windows) { "pyd" } else { "abi3.so" };
    let library = project
        .beside("modules")
        .join(format!("{}_{stamp:016x}", project.name))
        .join(format!("{}.{ending}", project.name));
    if let Some(file) = rejected {
        Project::quarantine(&library, file)?;
    }
    if let Some(python) = python.filter(|_| !library.is_file()) {
        let names: Vec<_> = paths.iter().filter_map(|path| path.file_name()).collect();
        let names: Vec<_> = names.iter().map(|name| name.to_string_lossy()).collect();
        let _ = writeln!(io::stderr(), "carnelian: compiling {}", names.join(", "));

        let built = match project.build(python)? {
            Ok(built) => built,
            Err((said, _)) => return Ok(Err(format!("its Rust does not compile:\n\n{said}"))),
        };
        put(&built, &library, symbols)?;
    }
    drop(lock);
    let parts = parts.into_iter().map(|part| (part.path, part.name)).collect();
    Ok(Ok(Extension { library, name: project.name, parts }))
}

/// Puts a library where Python loads it from. It is there as a whole or not at all.
fn put(built: &Path, library: &Path, symbols: bool) -> io::Result<()> {
    let slot = library.parent().unwrap_or(Path::new(""));
    let root = slot.parent().unwrap_or(Path::new(""));
    fs::create_dir_all(slot)?;

    // Those that nobody can be about to load any more. Windows keeps one that is in use.
    let is_old = |path: &Path| -> Option<bool> {
        let age = fs::metadata(path).ok()?.modified().ok()?.elapsed().ok()?;
        Some(age > Duration::from_secs(24 * 60 * 60))
    };

    let own = slot.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let same = own.rsplit_once('_').map_or("", |(name, _)| name).to_owned();
    for entry in fs::read_dir(root)? {
        let path = entry?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let is_same = name.starts_with(&same) && path != slot;
        if is_same && is_old(&path) == Some(true) {
            let _ = if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) };
        }
    }

    let pdb = built.with_extension("pdb");
    if symbols && pdb.is_file() {
        let _ = fs::copy(&pdb, library.with_extension("pdb"));
    }

    let part = library.with_extension("part");
    fs::copy(built, &part)?;
    File::options().append(true).open(&part)?.set_modified(std::time::SystemTime::now())?;
    fs::rename(part, library)
}

/// The Rust that gives each file a module of Python.
fn entry(name: &str, all: &Together, parts: &[Part]) -> String {
    let mut lines = String::new();
    for Part { path, name, doc } in parts {
        let way = &all.ways[path];
        lines += &format!("    let part = PyModule::new(all.py(), {name:?})?;\n");
        if let Some(doc) = doc {
            lines += &format!("    part.setattr(\"__doc__\", {doc:?})?;\n");
        }

        lines += &format!("    {way}::python::crn::set_traceback(capture);\n");
        lines += &format!("    {way}::python::add_to(&part)?;\n    all.add({name:?}, part)?;\n");
    }
    EXTENSION
        .replace("{TRACEBACK}", crate::backend::rust::TRACEBACK)
        .replace("{NAME}", name)
        .replace("{PARTS}", lines.trim())
}

/// The extension module, with `{PARTS}` where those of the files are made.
const EXTENSION: &str = include_str!("sources/extension.rs");
