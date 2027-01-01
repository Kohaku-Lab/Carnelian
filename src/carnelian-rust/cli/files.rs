//! What the command does with files.

use std::collections::BTreeMap;
use std::path::Path;
use std::{env, fs, io};

use crate::backend::rust::Rust;
use crate::cargo::{self, settle, Checked, Crates, Shared};
use crate::cli::nearby::note_nearby;
use crate::cli::run::{Streams, DONE, FAILED, WRONG};
use crate::cli::wasm::unsupported;
use crate::diagnostics::{render, Diagnostic};
use crate::form::rust::Module;
use crate::program::Program;
use crate::source::SourceFile;
use crate::syntax::{self, NoLayout};

/// Says everything that is wrong with the files.
pub fn check(files: &[&str], to: &mut Streams) -> io::Result<i32> {
    let mut worst = DONE;
    let mut projects = BTreeMap::new();
    for path in files {
        let Some(file) = read(path, to)? else {
            worst = worst.max(FAILED);
            continue;
        };
        let mut crates = to.project(&file.name)?;

        if let Some(root) = crates.source_project() {
            let shared = projects.entry(root.to_owned()).or_default();
            if checked(&file, &mut crates, shared, to)?.is_none() {
                worst = worst.max(WRONG);
            }
        } else if checked(&file, &mut crates, &mut Shared::default(), to)?.is_none() {
            worst = worst.max(WRONG);
        }
    }

    for (root, shared) in projects {
        if let Some(why) = shared.library.missing(&root) {
            writeln!(to.err, "carnelian: {why}")?;
            worst = worst.max(WRONG);
        }
    }
    Ok(worst)
}

/// The checked program of a file in a project, with its library requirements recorded.
pub(super) fn checked(
    file: &SourceFile,
    crates: &mut Crates,
    shared: &mut Shared,
    to: &mut Streams,
) -> io::Result<Option<Program>> {
    let Some((module, _, program)) = compile_with_used(file, crates, shared, None, to)? else {
        return Ok(None);
    };
    if crates.source_project().is_some() {
        shared.library.add(&crate::rust(&module, file).text);
    }
    Ok(Some(program))
}

/// Lays out the files. With `is_check` it says which ones would change, and changes none.
pub fn format(files: &[&str], is_check: bool, to: &mut Streams) -> io::Result<i32> {
    let mut worst = DONE;
    for path in files {
        let Some(file) = read(path, to)? else {
            worst = FAILED;
            continue;
        };

        let made = match syntax::format(&file) {
            Ok(made) => made,
            Err(NoLayout::Wrong(found)) => {
                say(&found, &file, to)?;
                worst = worst.max(WRONG);
                continue;
            }

            Err(NoLayout::Changed(before, after)) => {
                let whose = "which is a mistake of Carnelian; it was left as it is";
                writeln!(to.err, "carnelian: {path} would say something else then, {whose}")?;
                writeln!(to.err, "    {}\n    {}", before.trim(), after.trim())?;
                worst = FAILED;
                continue;
            }
        };

        if made == file.text {
            continue;
        }

        if is_check {
            writeln!(to.out, "{path} would change")?;
            worst = worst.max(WRONG);
        } else {
            // The line ends stay as they were.
            let is_windows = fs::read_to_string(path)?.contains("\r\n");
            let made = if is_windows { made.replace('\n', "\r\n") } else { made };
            fs::write(path, made)?;
            writeln!(to.out, "{path}")?;
        }
    }
    Ok(worst)
}

/// Writes the Rust of a file to `made`, or to the terminal.
pub fn build(file: &str, made: Option<&str>, to: &mut Streams) -> io::Result<i32> {
    let Some(source) = read(file, to)? else {
        return Ok(FAILED);
    };
    let mut crates = to.project(&source.name)?;
    let mut checked = match Checked::read(Path::new(&source.name), &source, &mut crates) {
        Ok(checked) => checked,
        Err(found) => {
            say(&found, &source, to)?;
            return Ok(WRONG);
        }
    };

    let mut shared = Shared::default();
    shared.note_program(&checked.program, &checked.path);
    let wrong = note_nearby(&mut checked, &mut crates, &mut shared);
    if !wrong.is_empty() {
        say(&wrong, &source, to)?;
        return Ok(WRONG);
    }

    let rust = match shared.lower_compile(&mut checked.program, &source, false) {
        Ok(rust) => rust.text,
        Err(found) => {
            say(&found, &source, to)?;
            return Ok(WRONG);
        }
    };

    let rust = if let Some(n) = crates.description() { format!("// {n}\n{rust}") } else { rust };
    let rust = match made.map(|made| Path::new(made).parent()) {
        Some(Some(near)) if near != Path::new("") => cargo::formatted(rust, near),
        Some(_) => cargo::formatted(rust, Path::new(".")),
        None => rust,
    };
    write(&rust, made, to)
}

/// The entry module, the Rust of its imports and the checked entry program.
type Compiled = (Module, Vec<(std::path::PathBuf, Rust)>, Program);

/// Checks and lowers the entry file and every local file it imports.
pub(super) fn compile_with_used(
    file: &SourceFile,
    crates: &mut Crates,
    shared: &mut Shared,
    target: Option<&str>,
    to: &mut Streams,
) -> io::Result<Option<Compiled>> {
    let mut main = match Checked::read(Path::new(&file.name), file, crates) {
        Ok(main) => main,
        Err(found) => {
            say(&found, file, to)?;
            return Ok(None);
        }
    };
    shared.note_program(&main.program, &main.path);

    // Check all imported files first so cross-file `any` traits are known before lowering.
    let mut checked = Vec::new();
    for (path, other) in crates.files.used.clone() {
        match Checked::read(&path, &other, crates) {
            Ok(one) => {
                shared.note_program(&one.program, &path);
                checked.push(one);
            }

            Err(found) => {
                say(&found, &other, to)?;
                return Ok(None);
            }
        }
    }

    let mut all: Vec<_> = std::iter::once(&mut main).chain(&mut checked).collect();
    let wrong = settle(&mut all, false);
    for (at, found) in &wrong {
        say(found, &all[*at].file, to)?;
    }
    if !wrong.is_empty() {
        return Ok(None);
    }

    let Some(module) = lower(&mut main.program, file, shared, target, to)? else {
        return Ok(None);
    };

    let mut others = Vec::new();
    for Checked { path, file: other, mut program, .. } in checked {
        let Some(used) = lower(&mut program, &other, shared, target, to)? else {
            return Ok(None);
        };
        let rust = crate::rust(&used, &other);
        shared.library.add(&rust.text);
        others.push((path, rust));
    }
    Ok(Some((module, others, main.program)))
}

/// The module of one file and its requirements on the target.
fn lower(
    program: &mut Program,
    source: &SourceFile,
    shared: &mut Shared,
    target: Option<&str>,
    to: &mut Streams,
) -> io::Result<Option<Module>> {
    let module = match shared.lower_module(program, source, false) {
        Ok(module) => module,
        Err(found) => {
            say(&found, source, to)?;
            return Ok(None);
        }
    };

    if let Some(why) = target.and_then(|t| unsupported(&module, program, t)) {
        writeln!(to.err, "carnelian: {}: {why}", source.name)?;
        return Ok(None);
    }
    Ok(Some(module))
}

/// Lets the project in this folder stand without Carnelian.
pub fn eject(to: &mut Streams) -> io::Result<i32> {
    match cargo::eject(&env::current_dir()?)? {
        Ok(said) => {
            said.iter().try_for_each(|line| writeln!(to.out, "{line}"))?;
            writeln!(to.out, "The `.crn` files are still there, and nothing uses them.")?;
            Ok(DONE)
        }
        Err(why) => {
            writeln!(to.err, "{why}\n\ncarnelian: nothing was changed")?;
            Ok(WRONG)
        }
    }
}

/// Writes the stub of several files to `made`, or to the terminal.
pub fn stubs(files: &[&str], made: Option<&str>, to: &mut Streams) -> io::Result<i32> {
    let mut sources = Vec::new();
    for path in files {
        match read(path, to)? {
            Some(file) => sources.push(file),
            None => return Ok(FAILED),
        }
    }

    match crate::stubs_with(&sources, to.numbers) {
        Ok(text) => write(&text, made, to),
        Err(found) => {
            for (file, found) in sources.iter().zip(&found) {
                say(found, file, to)?;
            }
            Ok(WRONG)
        }
    }
}

/// Writes a text to `made`, or to the terminal.
fn write(text: &str, made: Option<&str>, to: &mut Streams) -> io::Result<i32> {
    let Some(made) = made else {
        write!(to.out, "{text}")?;
        return Ok(DONE);
    };

    match fs::write(made, text) {
        Ok(()) => Ok(DONE),
        Err(why) => {
            writeln!(to.err, "carnelian: cannot write {made}: {why}")?;
            Ok(FAILED)
        }
    }
}

/// A file, unless it cannot be read, which is said.
pub fn read(path: &str, to: &mut Streams) -> io::Result<Option<SourceFile>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(SourceFile::new(path.replace('\\', "/"), &text))),
        Err(why) => {
            writeln!(to.err, "carnelian: cannot read {path}: {why}")?;
            Ok(None)
        }
    }
}

/// Says what is wrong with a file.
pub fn say(found: &[Diagnostic], file: &SourceFile, to: &mut Streams) -> io::Result<()> {
    for one in found {
        writeln!(to.err, "{}", render(one, file))?;
    }
    Ok(())
}
