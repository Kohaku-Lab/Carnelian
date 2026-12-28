//! What a `build.rs` calls.

use std::path::{Path, PathBuf};
use std::{env, fs, io, process};

use crate::cargo::crates::Crates;
use crate::cargo::files::renew;
use crate::cargo::messages::Map;
use crate::diagnostics::render;
use crate::source::SourceFile;

/// The name of the file that a folder with `.crn` files gets.
const MADE: &str = "carnelian.rs";

/// Turns every `.crn` file in a folder, and in those below it, into Rust. To be called from `build.rs`.
///
/// Each folder gets a file with a module for each of its `.crn` files. It is taken in with
/// `include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));`, and for the folder `kv` with `"/kv/carnelian.rs"`.
///
/// When a program is wrong, this says what is wrong and ends the build.
pub fn build(folder: impl AsRef<Path>) {
    let folder = folder.as_ref();
    println!("cargo::rerun-if-changed={}", folder.display());

    let Some(out) = env::var_os("OUT_DIR") else {
        eprintln!("carnelian: `carnelian::build` is for a build.rs, which cargo runs");
        process::exit(1);
    };
    match folders(folder, Path::new(&out)) {
        Ok(0) => {}
        Ok(_) => process::exit(1),
        Err(why) => {
            eprintln!("carnelian: cannot turn {} into Rust: {why}", folder.display());
            process::exit(1);
        }
    }
}

/// Writes the Rust for a folder to `out`, and that for each folder in it. Gives the number of mistakes.
fn folders(folder: &Path, out: &Path) -> io::Result<usize> {
    let mut paths: Vec<PathBuf> =
        fs::read_dir(folder)?.map(|one| Ok(one?.path())).collect::<io::Result<_>>()?;
    paths.sort();

    let is_program = |path: &&PathBuf| path.extension().is_some_and(|end| end == "crn");
    let programs: Vec<&PathBuf> = paths.iter().filter(is_program).collect();
    let mut wrong = modules(&programs, &out.join(MADE))?;

    for inner in paths.iter().filter(|path| path.is_dir()) {
        wrong += folders(inner, &out.join(inner.file_name().unwrap_or_default()))?;
    }
    Ok(wrong)
}

/// Writes a module for each file to `made`. Gives the number of mistakes, which are said.
fn modules(programs: &[&PathBuf], made: &Path) -> io::Result<usize> {
    let mut text = String::new();
    let mut map = Map::default();
    let mut wrong = 0;

    // cargo runs a `build.rs` in the folder of its project.
    let mut crates = Crates::of(&env::current_dir()?);
    for path in programs {
        let name = path.display().to_string().replace('\\', "/");
        let file = SourceFile::new(name, &fs::read_to_string(path)?);

        let rust = match crate::compile_with(&file, &mut crates) {
            Ok(rust) => rust,
            Err(found) => {
                found.iter().for_each(|one| eprintln!("{}", render(one, &file)));
                wrong += found.len();
                continue;
            }
        };

        // The module, and where its lines come from.
        text += &format!("pub mod {} {{\n{}}}\n", module_name(path)?, rust.text);
        map.skip();
        map.add(&fs::canonicalize(path)?.display().to_string(), &rust);
        map.skip();
    }

    renew(made, &text)?;
    map.write(made)?;
    Ok(wrong)
}

/// The name of the module for a file.
fn module_name(path: &Path) -> io::Result<String> {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let is_letter = |one: char| one.is_alphanumeric() || one == '_';

    if name.starts_with(|one: char| one.is_numeric()) || !name.chars().all(is_letter) {
        let message = format!("{} cannot be the name of a module", path.display());
        return Err(io::Error::new(io::ErrorKind::InvalidInput, message));
    }
    Ok(crate::lower::name(&name))
}
