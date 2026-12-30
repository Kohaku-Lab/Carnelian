//! What the command does with files.

use std::collections::BTreeMap;
use std::path::Path;
use std::{env, fs, io};

use crate::backend::rust::Rust;
use crate::cargo::{self, Crates, Makes, NoStart, Shared};
use crate::cli::nearby::note_nearby_subclasses;
use crate::cli::run::{Streams, DONE, FAILED, WRONG};
use crate::diagnostics::{render, Diagnostic};
use crate::program::is_public;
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
        let mut crates = Crates::near(&file.name);

        if let Some(root) = crates.source_project() {
            let shared = projects.entry(root.to_owned()).or_default();
            if let Some((module, _)) = compile_with_used(&file, &mut crates, shared, to)? {
                shared.library.add(&crate::rust(&module, &file).text);
            } else {
                worst = worst.max(WRONG);
            }
        } else if let Err(found) = crate::compile_with(&file, &mut crates) {
            say(&found, &file, to)?;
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
    let mut crates = Crates::near(&source.name);
    let mut program = match crate::program(&source, &mut crates) {
        Ok(program) => program,
        Err(found) => {
            say(&found, &source, to)?;
            return Ok(WRONG);
        }
    };

    let mut shared = Shared::default();
    shared.note_program(&program, Path::new(&source.name));
    if program.classes.iter().any(|class| is_public(&class.name)) {
        note_nearby_subclasses(Path::new(&source.name), &mut crates, &mut shared);
    }

    let rust = match shared.lower_compile(&mut program, &source, false) {
        Ok(rust) => rust.text,
        Err(found) => {
            say(&found, &source, to)?;
            return Ok(WRONG);
        }
    };

    let rust = match made.map(|made| Path::new(made).parent()) {
        Some(Some(near)) if near != Path::new("") => cargo::formatted(rust, near),
        Some(_) => cargo::formatted(rust, Path::new(".")),
        None => rust,
    };
    write(&rust, made, to)
}

/// Runs a file that has a `main` with these arguments, built as `makes` says. Gives its exit code.
pub fn start(path: &str, args: &[&str], makes: Makes, to: &mut Streams) -> io::Result<i32> {
    let Some(file) = read(path, to)? else {
        return Ok(FAILED);
    };

    let mut crates = Crates::near(path);
    let mut shared = Shared::default();
    let Some((module, others)) = compile_with_used(&file, &mut crates, &mut shared, to)? else {
        return Ok(WRONG);
    };

    let rust = crate::rust(&module, &file);
    let args = args.strip_prefix(&["--"]).unwrap_or(args);
    let why = match cargo::start(&file.name, &module, &rust, &others, &crates, args, makes) {
        Ok(code) => return Ok(code),
        Err(why) => why,
    };

    // What went wrong.
    let name = &file.name;
    match why {
        NoStart::NoMain => writeln!(to.err, "carnelian: {name} has no `def main():` to run")?,
        NoStart::OnlyThere => writeln!(to.err, "carnelian: {name}: {}", crates.run_hint())?,
        NoStart::Failed(why) => writeln!(to.err, "carnelian: cannot run cargo: {why}")?,
        NoStart::Broken { said, is_own: true } => {
            write!(to.err, "{said}")?;
            return Ok(WRONG);
        }

        NoStart::Broken { said, .. } => {
            let whose = "which can be a mistake of Carnelian";
            writeln!(to.err, "{said}carnelian: the Rust of {name} does not compile, {whose}")?;
        }
    }
    Ok(FAILED)
}

/// The lowered entry module and the compiled Rust of every imported local file.
type Compiled = (crate::form::rust::Module, Vec<(std::path::PathBuf, Rust)>);

/// Checks and lowers the entry file and every local file it imports.
fn compile_with_used(
    file: &SourceFile,
    crates: &mut Crates,
    shared: &mut Shared,
    to: &mut Streams,
) -> io::Result<Option<Compiled>> {
    let mut main_program = match crate::program(file, crates) {
        Ok(program) => program,
        Err(found) => {
            say(&found, file, to)?;
            return Ok(None);
        }
    };
    shared.note_program(&main_program, std::path::Path::new(&file.name));

    // Check all imported files first so cross-file `any` traits are known before lowering.
    let mut checked = Vec::new();
    for (path, other) in crates.files.used.clone() {
        match crate::program(&other, crates) {
            Ok(program) => {
                shared.note_program(&program, &path);
                checked.push((path, other, program));
            }

            Err(found) => {
                say(&found, &other, to)?;
                return Ok(None);
            }
        }
    }

    let module = match shared.lower_module(&mut main_program, file, false) {
        Ok(module) => module,
        Err(found) => {
            say(&found, file, to)?;
            return Ok(None);
        }
    };

    let mut others = Vec::new();
    for (path, other, mut program) in checked {
        match shared.lower_compile(&mut program, &other, false) {
            Ok(rust) => others.push((path, rust)),
            Err(found) => {
                say(&found, &other, to)?;
                return Ok(None);
            }
        }
    }
    Ok(Some((module, others)))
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

    match crate::stubs(&sources) {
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
