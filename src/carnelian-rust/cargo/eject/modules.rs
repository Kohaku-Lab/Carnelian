//! The lines that take in what `build.rs` made, as declarations of modules.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::{fs, io};

use crate::cargo::files::{below, module_name};
use crate::types::rust::module_item;

/// The start of the line that takes in the Rust of a folder.
const INCLUDE: &str = "include!(";
/// The name of the file that it takes in.
const MADE: &str = "carnelian.rs";

/// What becomes of the files that take modules in.
pub struct Replaced {
    /// Each of these files, with its new text.
    pub files: Vec<(PathBuf, String)>,
    /// The folders whose modules nobody takes in.
    pub missing: Vec<PathBuf>,
}

/// Declares the modules of `folder`, and of those below it, where a file of the project takes them in. Or
/// says why that cannot be done.
pub fn replace_includes(project: &Path, folder: &Path) -> io::Result<Result<Replaced, String>> {
    let programs = below(&project.join(folder), "crn")?;
    let relative = |path: &Path| path.strip_prefix(project).unwrap_or(path).to_owned();
    let mut missing: BTreeSet<PathBuf> =
        programs.iter().filter_map(|path| path.parent()).map(relative).collect();

    for program in &programs {
        missing.remove(&relative(program).with_extension(""));
    }

    let mut files = Vec::new();
    for path in below(project, "rs")? {
        let (path, mut text) = (relative(&path), fs::read_to_string(&path)?);
        let mut is_new = false;

        while let Some((start, end, inner)) = include(&text) {
            if start > 0 && !text[..start].ends_with('\n') {
                let line = text[..start].lines().count();
                let shown = path.display();
                return Ok(Err(format!("{shown}:{line}: this `include!` is not at the left edge")));
            }

            // A line for each program of that folder.
            let inner = folder.join(inner);
            let own =
                programs.iter().filter(|one| one.parent().map(relative) == Some(inner.clone()));
            let lines = own.map(|one| declaration(&path, &relative(one)));
            let lines = lines.collect::<io::Result<Vec<String>>>()?;

            text.replace_range(start..end, &lines.join("\n"));
            missing.remove(&inner);
            is_new = true;
        }

        if let Some(cleaned) = strip_traceback_install(&text) {
            text = cleaned;
            is_new = true;
        }

        if is_new {
            files.push((path, text));
        }
    }
    Ok(Ok(Replaced { files, missing: missing.into_iter().collect() }))
}

/// Removes standalone `carnelian_tracebacks::install();` lines once Carnelian is ejected.
fn strip_traceback_install(text: &str) -> Option<String> {
    let mut kept = String::with_capacity(text.len());
    let mut removed = false;

    for line in text.split_inclusive('\n') {
        if line.trim() == "carnelian_tracebacks::install();" {
            removed = true;
        } else {
            kept.push_str(line);
        }
    }
    removed.then_some(kept)
}

/// Where a text takes in what `build.rs` made, and for which folder below the one that it was called with.
pub fn include(text: &str) -> Option<(usize, usize, PathBuf)> {
    let starts = text.match_indices(INCLUDE).map(|(start, _)| start);

    starts.into_iter().find_map(|start| {
        let end = start + text[start..].find(';')? + 1;
        let said = &text[start..end];
        let path = said.rsplit('"').nth(1)?;
        let inner = path.strip_suffix(MADE)?.trim_matches('/');
        said.contains("OUT_DIR").then(|| (start, end, PathBuf::from(inner)))
    })
}

/// `pub mod name;` in `file` for the program at `program`, with a path where Rust would look elsewhere.
fn declaration(file: &Path, program: &Path) -> io::Result<String> {
    let name = module_name(program)?;
    let (folder, stem) = (file.parent(), file.file_stem().unwrap_or_default());

    let is_root = ["lib", "main", "mod"].iter().any(|root| stem == *root);
    let looks_in = folder.map(|folder| if is_root { folder.into() } else { folder.join(stem) });
    if looks_in.as_deref() == program.parent() {
        return Ok(format!("{};", module_item(&name)));
    }

    let made = program.with_file_name(format!("{}.rs", name.trim_start_matches("r#")));
    let path = from(folder.unwrap_or(Path::new("")), &made);
    Ok(format!("#[path = \"{path}\"]\n{};", module_item(&name)))
}

/// The way from a folder to a file.
fn from(folder: &Path, file: &Path) -> String {
    let parts = |path: &Path| -> Vec<String> {
        let parts = path.components().filter(|part| !matches!(part, Component::CurDir));
        parts.map(|part| part.as_os_str().to_string_lossy().into_owned()).collect()
    };

    let (folder, file) = (parts(folder), parts(file));
    let common = folder.iter().zip(&file).take_while(|(one, other)| one == other).count();
    let up = folder[common..].iter().map(|_| "..".to_owned());
    up.chain(file[common..].iter().cloned()).collect::<Vec<String>>().join("/")
}
