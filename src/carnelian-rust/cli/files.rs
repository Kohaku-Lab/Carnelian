//! What the command does with files.

use std::{env, fs, io};

use crate::backend::rust::Rust;
use crate::cargo::{self, Crates, NoStart, Shared};
use crate::cli::run::{Streams, DONE, FAILED, WRONG};
use crate::diagnostics::{render, Diagnostic};
use crate::source::SourceFile;
use crate::syntax::{self, NoLayout};

/// Says everything that is wrong with the files.
pub fn check(files: &[&str], to: &mut Streams) -> io::Result<i32> {
    let mut worst = DONE;

    for file in files {
        if let Err(code) = rust_of(file, to)? {
            worst = worst.max(code);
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
    match rust_of(file, to)? {
        Ok(rust) => write(&rust.text, made, to),
        Err(code) => Ok(code),
    }
}

/// Runs a file that has a `main` with these arguments, and gives its exit code.
pub fn start(path: &str, args: &[&str], to: &mut Streams) -> io::Result<i32> {
    let Some(file) = read(path, to)? else {
        return Ok(FAILED);
    };

    let mut crates = Crates::near(path);
    let mut shared = Shared::default();
    let module = match shared.forms(&file, &mut crates, false) {
        Ok(module) => module,
        Err(found) => {
            say(&found, &file, to)?;
            return Ok(WRONG);
        }
    };

    // The Rust of the other files that it takes names from, which nothing is wrong with.
    let mut others = Vec::new();
    for (path, other) in crates.files.used.clone() {
        match shared.compile(&other, &mut crates, false) {
            Ok(rust) => others.push((path, rust)),
            Err(found) => {
                say(&found, &other, to)?;
                return Ok(WRONG);
            }
        }
    }

    let rust = crate::rust(&module, &file);
    let why = match cargo::start(&file.name, &module, &rust, &others, &crates, args) {
        Ok(code) => return Ok(code),
        Err(why) => why,
    };

    // What went wrong.
    let name = &file.name;
    match why {
        NoStart::NoMain => writeln!(to.err, "carnelian: {name} has no `def main():` to run")?,
        NoStart::OnlyThere => writeln!(to.err, "carnelian: {name}: {}", cargo::ONLY_THERE)?,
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

/// The Rust of a file, or the exit code after what is wrong was said.
fn rust_of(path: &str, to: &mut Streams) -> io::Result<Result<Rust, i32>> {
    let Some(file) = read(path, to)? else {
        return Ok(Err(FAILED));
    };

    match crate::compile(&file) {
        Ok(rust) => Ok(Ok(rust)),
        Err(found) => {
            say(&found, &file, to)?;
            Ok(Err(WRONG))
        }
    }
}
