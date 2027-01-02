//! Leaving Carnelian: a project gets the Rust of its `.crn` files, and needs nothing else of it.

mod manifest;
mod modules;

use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::backend::python::HEAD;
use crate::cargo::crates::Crates;
use crate::cargo::eject::manifest::{build_script, without_carnelian};
use crate::cargo::eject::modules::{replace_includes, Replaced};
use crate::cargo::files::{below, formatted, module_name};
use crate::cargo::{settle, Checked, Shared};
use crate::diagnostics::render;
use crate::source::SourceFile;
use crate::types::rust::module_item;

/// A file as it will be.
struct Change {
    path: PathBuf,
    /// Its text, or nothing when it is to go.
    text: Option<String>,
    /// What happens to it, for the user.
    said: String,
}

/// Lets the project in a folder stand without Carnelian. Gives what was done, a line for each file, or
/// why nothing was done at all. The `.crn` files stay.
pub fn eject(project: &Path) -> io::Result<Result<Vec<String>, String>> {
    let changes = match changes(project)? {
        Ok(changes) => changes,
        Err(why) => return Ok(Err(why)),
    };

    let mut said = Vec::new();
    for change in changes {
        match &change.text {
            Some(text) => fs::write(project.join(&change.path), text)?,
            None => fs::remove_file(project.join(&change.path))?,
        }
        said.push(format!("{}: {}", shown(&change.path), change.said));
    }
    Ok(Ok(said))
}

/// Everything that has to change, or why it cannot. Nothing is written so far.
fn changes(project: &Path) -> io::Result<Result<Vec<Change>, String>> {
    let read = |name: &str| fs::read_to_string(project.join(name));
    let (Ok(script), Ok(manifest)) = (read("build.rs"), read("Cargo.toml")) else {
        return Ok(Err("a project with a Cargo.toml and a build.rs is needed here".to_owned()));
    };
    let Some((folder, text)) = build_script(&script) else {
        let why = "build.rs does not say `carnelian::build(\"...\");` once, with a folder";
        return Ok(Err(why.to_owned()));
    };

    // The Rust of each program, and the lines that take it in.
    let folder = Path::new(folder);
    let mut changes = match programs(project, folder)? {
        Ok(changes) => changes,
        Err(why) => return Ok(Err(why)),
    };

    let Replaced { files, missing } = match replace_includes(project, folder)? {
        Ok(replaced) => replaced,
        Err(why) => return Ok(Err(why)),
    };
    if let Some(folder) = missing.first() {
        let why = format!("no file takes in what {} has, with an `include!`", shown(folder));
        return Ok(Err(why));
    }

    changes.extend(files.into_iter().map(|(path, text)| {
        let said = "declares its modules itself".to_owned();
        Change { path, text: Some(text), said }
    }));

    // What cargo knew of it.
    let said = match &text {
        Some(_) => "no longer calls Carnelian",
        None => "is gone, because it did nothing else",
    };
    changes.push(Change { path: "build.rs".into(), text, said: said.to_owned() });
    if let Some(text) = without_carnelian(&manifest) {
        let said = "no longer needs Carnelian".to_owned();
        changes.push(Change { path: "Cargo.toml".into(), text: Some(text), said });
    }

    changes.extend(stubs(project)?);
    Ok(Ok(changes))
}

/// The stubs for Python, which say where they came from.
fn stubs(project: &Path) -> io::Result<Vec<Change>> {
    let mut changes = Vec::new();

    for path in below(project, "pyi")? {
        if let Some(text) = fs::read_to_string(&path)?.strip_prefix(HEAD) {
            let path = path.strip_prefix(project).unwrap_or(&path).to_owned();
            let text = Some(text.trim_start().to_owned());
            changes.push(Change { path, text, said: "is yours from now on".to_owned() });
        }
    }
    Ok(changes)
}

/// Every `.crn` file in a folder and below it, and what is wrong with them.
fn checked(
    project: &Path,
    folder: &Path,
    shared: &mut Shared,
) -> io::Result<(Vec<Checked>, Vec<String>)> {
    let mut crates = Crates::of(project);
    let (mut checked, mut wrong) = (Vec::new(), Vec::new());

    for path in below(&project.join(folder), "crn")? {
        let path = path.strip_prefix(project).unwrap_or(&path).to_owned();
        let file = SourceFile::new(shown(&path), &fs::read_to_string(project.join(&path))?);
        match Checked::read(&path, &file, &mut crates) {
            Ok(one) => {
                shared.note_program(&one.program, &path);
                checked.push(one);
            }
            Err(found) => wrong.extend(found.iter().map(|one| render(one, &file))),
        }
    }

    let mut all: Vec<_> = checked.iter_mut().collect();
    for (at, found) in settle(&mut all, false) {
        wrong.extend(found.iter().map(|one| render(one, &all[at].file)));
    }
    Ok((checked, wrong))
}

/// A file of Rust for each `.crn` file in a folder and below it, or what is wrong with them.
fn programs(project: &Path, folder: &Path) -> io::Result<Result<Vec<Change>, String>> {
    let mut shared = Shared::default();
    let (checked, mut wrong) = checked(project, folder, &mut shared)?;
    shared.compile_in_folders(checked.iter());
    let mut changes = Vec::new();

    for Checked { path, file, mut program, .. } in checked {
        let mut rust = match shared.lower_compile(&mut program, &file, true) {
            Ok(made) => formatted(made.text, project),
            Err(found) => {
                wrong.extend(found.iter().map(|one| render(one, &file)));
                continue;
            }
        };

        let folder = project.join(path.with_extension(""));
        if folder.is_dir() {
            for child in below(&folder, "crn")? {
                if child.parent() == Some(&folder) {
                    rust += &format!("\n{};\n", module_item(&module_name(&child)?));
                }
            }
        }

        let name = module_name(&path)?;
        let to = path.with_file_name(format!("{}.rs", name.trim_start_matches("r#")));
        if project.join(&to).exists() {
            wrong.push(format!("{} is there already\n", shown(&to)));
        }
        let said = format!("takes the place of {}", shown(&path));
        changes.push(Change { path: to, text: Some(rust), said });
    }

    if let Some(why) = shared.library.missing(project) {
        wrong.push(why);
    }
    match wrong.is_empty() {
        true => Ok(Ok(changes)),
        false => Ok(Err(wrong.join("\n").trim_end().to_owned())),
    }
}

/// A path as every system writes it.
fn shown(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

#[cfg(test)]
mod tests;
