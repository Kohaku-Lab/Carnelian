//! What a `build.rs` calls.

use std::path::{Path, PathBuf};
use std::{env, fs, io, process};

use crate::cargo::crates::{Crates, LOOKS};
use crate::cargo::files::{module_name, renew};
use crate::cargo::messages::Map;
use crate::cargo::stand_ins::{has_trait, stand_in};
use crate::cargo::Shared;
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
    println!("cargo::rerun-if-env-changed={LOOKS}");

    let Some(out) = env::var_os("OUT_DIR") else {
        eprintln!("carnelian: `carnelian::build` is for a build.rs, which cargo runs");
        process::exit(1);
    };

    let mut shared = Shared::default();
    match folders(folder, Path::new(&out), &mut shared) {
        Ok(0) if env::var_os(LOOKS).is_some() => {}
        Ok(0) => {
            if let Some(why) = shared.library.missing(Path::new(".")) {
                eprintln!("carnelian: {why}");
                process::exit(1);
            }
        }

        Ok(_) => process::exit(1),
        Err(why) => {
            eprintln!("carnelian: cannot turn {} into Rust: {why}", folder.display());
            process::exit(1);
        }
    }
}

/// Writes the Rust for a folder to `out`, and that for each folder in it. Gives the number of mistakes.
fn folders(folder: &Path, out: &Path, shared: &mut Shared) -> io::Result<usize> {
    let mut groups = Vec::new();
    collect_folders(folder, out, &mut groups)?;

    // cargo runs a `build.rs` in the folder of its project.
    let mut crates = Crates::of(&env::current_dir()?);
    if env::var_os(LOOKS).is_some() {
        write_all_stand_ins(&groups, shared, &mut crates)?;
        return Ok(0);
    }

    // Check every file first so cross-file `any` traits are known before lowering.
    let mut checked = Vec::new();
    let mut wrong = 0;
    for (made, programs) in groups {
        let mut ready = Vec::new();
        for path in programs {
            let name = path.display().to_string().replace('\\', "/");
            let file = SourceFile::new(name, &fs::read_to_string(&path)?);

            match crate::program(&file, &mut crates) {
                Ok(program) => {
                    shared.note_program(&program, &path);
                    ready.push((path, file, program));
                }

                Err(found) => {
                    found.iter().for_each(|one| eprintln!("{}", render(one, &file)));
                    wrong += found.len();
                }
            }
        }
        checked.push((made, ready));
    }

    for (made, ready) in checked {
        write_modules(ready, &made, shared)?;
    }
    Ok(wrong)
}

/// Collects `.crn` files for each folder and its subfolders in order.
fn collect_folders(
    folder: &Path,
    out: &Path,
    groups: &mut Vec<(PathBuf, Vec<PathBuf>)>,
) -> io::Result<()> {
    let mut paths: Vec<PathBuf> =
        fs::read_dir(folder)?.map(|one| Ok(one?.path())).collect::<io::Result<_>>()?;
    paths.sort();

    let programs: Vec<PathBuf> = paths
        .iter()
        .filter(|path| path.extension().is_some_and(|end| end == "crn"))
        .cloned()
        .collect();
    groups.push((out.join(MADE), programs));

    for inner in paths.iter().filter(|path| path.is_dir()) {
        collect_folders(inner, &out.join(inner.file_name().unwrap_or_default()), groups)?;
    }
    Ok(())
}

/// Writes stand-in modules across all folders when cargo inspects a project's own Rust types.
fn write_all_stand_ins(
    groups: &[(PathBuf, Vec<PathBuf>)],
    shared: &mut Shared,
    crates: &mut Crates,
) -> io::Result<()> {
    let mut loaded = Vec::new();
    for (made, programs) in groups {
        loaded.push((made, load_stand_in_group(programs, shared, crates)?));
    }

    // Any ancestor file whose `Any*` trait a trait-bearing file needs must compile in full too.
    for (_, entries) in &mut loaded {
        for (path, file, checked) in entries {
            if checked.is_none() && shared.needs_any(path) {
                if let Ok(program) = crate::program(file, crates) {
                    shared.note_program(&program, path);
                    *checked = Some(program);
                }
            }
        }
    }

    for (made, entries) in loaded {
        write_stand_in_group(made, entries, shared)?;
    }
    Ok(())
}

/// Reads a folder's `.crn` files and checks those that declare a trait.
fn load_stand_in_group(
    programs: &[PathBuf],
    shared: &mut Shared,
    crates: &mut Crates,
) -> io::Result<Vec<(PathBuf, SourceFile, Option<crate::program::Program>)>> {
    let mut entries = Vec::new();
    for path in programs {
        let name = path.display().to_string().replace('\\', "/");
        let file = SourceFile::new(name, &fs::read_to_string(path)?);
        // rustc compares each `impl` of a trait with it, so names are not enough for one.
        let checked = has_trait(&file).then(|| crate::program(&file, crates).ok()).flatten();
        if let Some(program) = &checked {
            shared.note_program(program, path);
        }
        entries.push((path.clone(), file, checked));
    }
    Ok(entries)
}

/// Writes full Rust for checked stand-in entries and lightweight stand-ins for the rest.
fn write_stand_in_group(
    made: &Path,
    entries: Vec<(PathBuf, SourceFile, Option<crate::program::Program>)>,
    shared: &mut Shared,
) -> io::Result<()> {
    let mut text = String::new();
    for (path, file, checked) in entries {
        let rust = match checked {
            Some(mut program) => shared.lower_compile(&mut program, &file, false).text,
            None => stand_in(&file),
        };
        text += &format!("pub mod {} {{\n{rust}}}\n", module_name(&path)?);
    }
    renew(made, &text)?;
    Map::default().write(made)
}

/// Lowers and writes a folder's checked modules to `made`.
fn write_modules(
    ready: Vec<(PathBuf, SourceFile, crate::program::Program)>,
    made: &Path,
    shared: &mut Shared,
) -> io::Result<()> {
    let mut text = String::new();
    let mut map = Map::default();
    for (path, file, mut program) in ready {
        let rust = shared.lower_compile(&mut program, &file, false);
        text += &format!("pub mod {} {{\n{}}}\n", module_name(&path)?, rust.text);
        map.skip();
        map.add(&fs::canonicalize(&path)?.display().to_string(), &rust);
        map.skip();
    }
    renew(made, &text)?;
    map.write(made)
}
