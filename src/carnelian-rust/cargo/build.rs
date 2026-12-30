//! What a `build.rs` calls.

use std::path::{Path, PathBuf};
use std::{env, fs, io, process};

use crate::cargo::crates::{Crates, LOOKS};
use crate::cargo::files::{missing_includes, module_name, renew};
use crate::cargo::library::is_listed;
use crate::cargo::messages::Map;
use crate::cargo::stand_ins::{has_trait, stand_in};
use crate::cargo::Shared;
use crate::diagnostics::{render, Diagnostic};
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

    missing_includes(folder, &groups)?;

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

    let out_name = out.file_name().and_then(|one| one.to_str()).unwrap_or("out");
    let root_made = out.join(MADE);
    let mut maps = Vec::new();
    for (made, ready) in checked {
        let rel = made.strip_prefix(out).unwrap_or(&made).to_string_lossy().replace('\\', "/");
        let map = write_modules(ready, &made, made == root_made, shared)?;
        maps.push((format!("{out_name}/{rel}"), map));
    }
    let sections: Vec<(&str, &Map)> = maps.iter().map(|(s, m)| (s.as_str(), m)).collect();
    renew(&out.join("carnelian.tb"), &Map::traceback_text(&sections))?;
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

    for (at, (made, entries)) in loaded.into_iter().enumerate() {
        write_stand_in_group(made, entries, at == 0, shared)?;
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

/// The errors that stop a build before its Rust is written.
fn incomplete(found: Vec<Diagnostic>, file: &SourceFile) -> io::Error {
    let text = found.iter().map(|one| render(one, file)).collect::<String>();
    io::Error::other(text)
}

/// Writes full Rust for checked stand-in entries and lightweight stand-ins for the rest.
fn write_stand_in_group(
    made: &Path,
    entries: Vec<(PathBuf, SourceFile, Option<crate::program::Program>)>,
    is_root: bool,
    shared: &mut Shared,
) -> io::Result<()> {
    let mut text = String::new();
    for (path, file, checked) in entries {
        let rust = match checked {
            Some(mut program) => {
                shared
                    .lower_compile(&mut program, &file, false)
                    .map_err(|e| incomplete(e, &file))?
                    .text
            }
            None => stand_in(&file),
        };

        text += &format!("pub mod {} {{\n{rust}{}}}\n", module_name(&path)?, nested(&path));
    }

    if is_root {
        text += "#[allow(dead_code)]\npub mod carnelian_tracebacks { pub fn install() {} }\n";
    }
    renew(made, &text)?;
    Map::default().write(made)
}

/// An adjacent folder adds submodules inside the file's own module.
fn nested(path: &Path) -> String {
    let folder = path.with_extension("");
    if !folder.is_dir() {
        return String::new();
    }
    let name = path.file_stem().unwrap().to_string_lossy();
    format!("include!(\"{name}/{MADE}\");\n")
}

/// Lowers and writes a folder's checked modules to `made`.
fn write_modules(
    ready: Vec<(PathBuf, SourceFile, crate::program::Program)>,
    made: &Path,
    is_root: bool,
    shared: &mut Shared,
) -> io::Result<Map> {
    let mut text = String::new();
    let mut map = Map::default();
    let mut has_python = false;
    let tb_mod = if is_root { "carnelian_tracebacks" } else { "__carnelian_tb" };

    for (path, file, mut program) in ready {
        let mut module =
            shared.lower_module(&mut program, &file, false).map_err(|e| incomplete(e, &file))?;
        if let Some(py) = &mut module.python {
            py.traceback = Some(["super", "super", tb_mod, "capture"].join("::"));
            has_python = true;
        }

        let rust = crate::rust(&module, &file);
        shared.library.add(&rust.text);
        let inner = nested(&path);
        text += &format!("pub mod {} {{\n{}{inner}}}\n", module_name(&path)?, rust.text);
        map.skip();
        map.add(&fs::canonicalize(&path)?.display().to_string(), &rust);
        if !inner.is_empty() {
            map.skip();
        }
        map.skip();
    }

    if is_root {
        // cargo warns of a crate that no line names, though the next program may need it.
        if fs::read_to_string("Cargo.toml").is_ok_and(|manifest| is_listed(&manifest)) {
            text += "#[allow(unused_imports)]\nuse carnelian_std as _;\n";
        }
        text += &root_traceback_mod();
    } else if has_python {
        text += &python_traceback_mod();
    }
    renew(made, &text)?;
    map.write(made)?;
    Ok(map)
}

/// Public traceback module included at the root of `OUT_DIR/carnelian.rs`.
fn root_traceback_mod() -> String {
    let inner = crate::backend::rust::TRACEBACK;
    let map = r#"const MAP: &str = include_str!(concat!(env!("OUT_DIR"), "/carnelian.tb"));"#;
    let install = concat!(
        "pub fn install() {\n",
        "    let previous = std::panic::take_hook();\n",
        "    std::panic::set_hook(Box::new(move |info| {\n",
        "        if !inner::print_if_mapped(info, MAP) { previous(info); }\n",
        "    }));\n}",
    );

    let cap = concat!(
        "#[doc(hidden)]\n",
        "pub fn capture(info: &std::panic::PanicHookInfo<'_>) -> String { inner::frames(info, MAP) }",
    );

    format!(
        "\n/// Installs Carnelian tracebacks for panics in `.crn` code.\n\
         #[allow(dead_code)]\npub mod carnelian_tracebacks {{\n\
         mod inner {{\n{inner}\n}}\n{map}\n{install}\n{cap}\n}}\n"
    )
}

/// Hidden module inside a subfolder's `carnelian.rs` for Python-bound panics.
fn python_traceback_mod() -> String {
    let inner = crate::backend::rust::TRACEBACK;
    let map = r#"const MAP: &str = include_str!(concat!(env!("OUT_DIR"), "/carnelian.tb"));"#;
    let cap =
        "pub fn capture(info: &std::panic::PanicHookInfo<'_>) -> String { inner::frames(info, MAP) }";
    format!(
        "\n#[cfg(feature = \"python\")]\n#[doc(hidden)]\npub mod __carnelian_tb {{\n\
         #[allow(dead_code)]\nmod inner {{\n{inner}\n}}\n{map}\n{cap}\n}}\n"
    )
}
