//! What a `build.rs` calls.

use std::path::{Path, PathBuf};
use std::{env, fs, io, process};

use crate::cargo::crates::{Crates, LOOKS};
use crate::cargo::files::{missing_includes, module_name, renew};
use crate::cargo::library::is_listed;
use crate::cargo::messages::Map;
use crate::cargo::stand_ins;
use crate::cargo::{settle, Checked, Shared};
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
    println!("cargo::rerun-if-changed=Cargo.toml");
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
        stand_ins::write_all(&groups, shared, &mut crates)?;
        return Ok(0);
    }

    missing_includes(folder, &groups)?;

    let (checked, wrong) = checked(groups, shared, &mut crates)?;
    if wrong > 0 {
        return Ok(wrong);
    }

    let files = checked.iter().flat_map(|(_, ready)| ready).map(|one| one.path.as_path());
    shared.compile_in_folders(files);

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
    Ok(0)
}

/// The files of each folder, with the file that their Rust goes to.
type Folders<T> = Vec<(PathBuf, Vec<T>)>;

/// Checks every file before the first becomes Rust, as each may ask something of the others. Says what is wrong, and
/// gives how much that is.
fn checked(
    groups: Folders<PathBuf>,
    shared: &mut Shared,
    crates: &mut Crates,
) -> io::Result<(Folders<Checked>, usize)> {
    let (mut checked, mut wrong) = (Vec::new(), 0);
    for (made, programs) in groups {
        let mut ready = Vec::new();
        for path in programs {
            let name = path.display().to_string().replace('\\', "/");
            let file = SourceFile::new(name, &fs::read_to_string(&path)?);

            match Checked::read(&path, &file, crates) {
                Ok(one) => {
                    shared.note_program(&one.program, &path);
                    ready.push(one);
                }

                Err(found) => {
                    found.iter().for_each(|one| eprintln!("{}", render(one, &file)));
                    wrong += found.len();
                }
            }
        }
        checked.push((made, ready));
    }

    let mut all: Vec<_> = checked.iter_mut().flat_map(|(_, ready)| ready).collect();
    for (at, found) in settle(&mut all, is_library()) {
        found.iter().for_each(|one| eprintln!("{}", render(one, &all[at].file)));
        wrong += found.len();
    }
    Ok((checked, wrong))
}

/// Whether other crates may use the one in this folder. Only Python uses a library for C.
fn is_library() -> bool {
    let manifest = fs::read_to_string("Cargo.toml").unwrap_or_default();
    let is_for_python = manifest.replace(' ', "").contains("crate-type=[\"cdylib\"]");
    Path::new("src/lib.rs").is_file() && !is_for_python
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

/// The errors that stop a build before its Rust is written.
pub(super) fn incomplete(found: Vec<Diagnostic>, file: &SourceFile) -> io::Error {
    let text = found.iter().map(|one| render(one, file)).collect::<String>();
    io::Error::other(text)
}

/// An adjacent folder adds submodules inside the file's own module.
pub(super) fn nested(path: &Path) -> String {
    let folder = path.with_extension("");
    if !folder.is_dir() {
        return String::new();
    }
    let name = path.file_stem().unwrap().to_string_lossy();
    format!("include!(\"{name}/{MADE}\");\n")
}

/// Lowers and writes a folder's checked modules to `made`.
fn write_modules(
    ready: Vec<Checked>,
    made: &Path,
    is_root: bool,
    shared: &mut Shared,
) -> io::Result<Map> {
    let mut text = String::new();
    let mut map = Map::default();
    let mut has_python = false;
    let tb_mod = if is_root { "carnelian_tracebacks" } else { "__carnelian_tb" };

    for Checked { path, file, mut program, .. } in ready {
        let mut module =
            shared.lower_module(&mut program, &file, false).map_err(|e| incomplete(e, &file))?;
        if let Some(py) = module.python.as_mut().filter(|one| !one.is_hidden) {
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
