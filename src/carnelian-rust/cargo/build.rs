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
    let mut paths: Vec<PathBuf> =
        fs::read_dir(folder)?.map(|one| Ok(one?.path())).collect::<io::Result<_>>()?;
    paths.sort();

    let is_program = |path: &&PathBuf| path.extension().is_some_and(|end| end == "crn");
    let programs: Vec<&PathBuf> = paths.iter().filter(is_program).collect();
    let mut wrong = modules(&programs, &out.join(MADE), shared)?;

    for inner in paths.iter().filter(|path| path.is_dir()) {
        wrong += folders(inner, &out.join(inner.file_name().unwrap_or_default()), shared)?;
    }
    Ok(wrong)
}

/// Writes a module for each file to `made`. Gives the number of mistakes, which are said.
fn modules(programs: &[&PathBuf], made: &Path, shared: &mut Shared) -> io::Result<usize> {
    let mut text = String::new();
    let mut map = Map::default();
    let mut wrong = 0;

    // cargo runs a `build.rs` in the folder of its project.
    let mut crates = Crates::of(&env::current_dir()?);
    for path in programs {
        let name = path.display().to_string().replace('\\', "/");
        let file = SourceFile::new(name, &fs::read_to_string(path)?);
        if env::var_os(LOOKS).is_some() {
            // rustc compares each `impl` of a trait with it, so names are not enough for one.
            let whole = has_trait(&file).then(|| shared.compile(&file, &mut crates, false).ok());
            let rust = whole.flatten().map_or_else(|| stand_in(&file), |rust| rust.text);
            text += &format!("pub mod {} {{\n{rust}}}\n", module_name(path)?);
            continue;
        }

        let rust = match shared.compile(&file, &mut crates, false) {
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
