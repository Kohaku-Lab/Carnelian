//! Leaving Carnelian: a project gets the Rust of its `.crn` files, and needs nothing else of it.

mod manifest;
mod modules;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fs, io};

use crate::backend::python::HEAD;
use crate::cargo::crates::Crates;
use crate::cargo::eject::manifest::{build_script, without_carnelian};
use crate::cargo::eject::modules::{replace_includes, Replaced};
use crate::cargo::files::{below, module_name};
use crate::cargo::Shared;
use crate::diagnostics::render;
use crate::source::SourceFile;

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

/// A file of Rust for each `.crn` file in a folder and below it, or what is wrong with them.
fn programs(project: &Path, folder: &Path) -> io::Result<Result<Vec<Change>, String>> {
    let mut crates = Crates::of(project);
    let mut shared = Shared::default();
    let (mut checked, mut changes, mut wrong) = (Vec::new(), Vec::new(), Vec::new());

    for path in below(&project.join(folder), "crn")? {
        let path = path.strip_prefix(project).unwrap_or(&path).to_owned();
        let file = SourceFile::new(shown(&path), &fs::read_to_string(project.join(&path))?);
        match crate::program(&file, &mut crates) {
            Ok(program) => {
                shared.note_program(&program, &path);
                checked.push((path, file, program));
            }
            Err(found) => wrong.extend(found.iter().map(|one| render(one, &file))),
        }
    }

    for (path, file, mut program) in checked {
        let mut rust = formatted(shared.lower_compile(&mut program, &file, true).text);
        let folder = project.join(path.with_extension(""));
        if folder.is_dir() {
            for child in below(&folder, "crn")? {
                if child.parent() == Some(&folder) {
                    rust += &format!("\npub mod {};\n", module_name(&child)?);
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

/// The text as rustfmt writes it, or as it is where there is no rustfmt.
fn formatted(text: String) -> String {
    let made = || -> io::Result<String> {
        let folder = std::env::temp_dir().join(format!("carnelian-eject-{}", std::process::id()));
        fs::create_dir_all(&folder)?;
        let file = folder.join("made.rs");
        fs::write(&file, &text)?;

        let done = Command::new("rustfmt").args(["--edition", "2021"]).arg(&file).output();
        let made = fs::read_to_string(&file)?;
        fs::remove_dir_all(&folder)?;
        match done?.status.success() {
            true => Ok(made),
            false => Err(io::Error::other("rustfmt failed")),
        }
    };
    made().unwrap_or(text)
}

/// A path as every system writes it.
fn shown(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

#[cfg(test)]
mod tests;
