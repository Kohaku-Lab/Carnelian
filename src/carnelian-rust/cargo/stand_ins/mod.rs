//! What stands for the files of a program while cargo looks at the Rust beside them.
//!
//! - `text`: the names of a file, without what is behind them

mod text;

use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::cargo::build::{incomplete, nested};
use crate::cargo::files::{module_name, renew};
use crate::cargo::messages::Map;
use crate::cargo::{settle, Checked, Crates, Shared};
use crate::source::SourceFile;
use crate::types::rust::module_item;

pub use text::{has_trait, stand_in};

/// Writes stand-in modules across all folders when cargo inspects a project's own Rust types.
pub fn write_all(
    groups: &[(PathBuf, Vec<PathBuf>)],
    shared: &mut Shared,
    crates: &mut Crates,
) -> io::Result<()> {
    let mut loaded = Vec::new();
    for (made, programs) in groups {
        loaded.push((made, load(programs, shared, crates)?));
    }

    // A file with a class that others are a kind of has a trait, too, and must compile in full.
    for (_, entries) in &mut loaded {
        for (path, file, checked) in entries {
            if checked.is_none() && shared.asks_of(path) {
                if let Ok(one) = Checked::read(path, file, crates) {
                    shared.note_program(&one.program, path);
                    *checked = Some(one);
                }
            }
        }
    }

    let entries = loaded.iter_mut().flat_map(|(_, entries)| entries);
    settle(&mut entries.filter_map(|(_, _, one)| one.as_mut()).collect::<Vec<_>>(), false);

    for (at, (made, entries)) in loaded.into_iter().enumerate() {
        write(made, entries, at == 0, shared)?;
    }
    Ok(())
}

/// Reads a folder's `.crn` files and checks those that declare a trait.
fn load(
    programs: &[PathBuf],
    shared: &mut Shared,
    crates: &mut Crates,
) -> io::Result<Vec<(PathBuf, SourceFile, Option<Checked>)>> {
    let mut entries = Vec::new();
    for path in programs {
        let name = path.display().to_string().replace('\\', "/");
        let file = SourceFile::new(name, &fs::read_to_string(path)?);
        // rustc compares each `impl` of a trait with it, so names are not enough for one.
        let checked = has_trait(&file).then(|| Checked::read(path, &file, crates).ok()).flatten();
        if let Some(one) = &checked {
            shared.note_program(&one.program, path);
        }
        entries.push((path.clone(), file, checked));
    }
    Ok(entries)
}

/// Writes full Rust for checked stand-in entries and lightweight stand-ins for the rest.
fn write(
    made: &Path,
    entries: Vec<(PathBuf, SourceFile, Option<Checked>)>,
    is_root: bool,
    shared: &mut Shared,
) -> io::Result<()> {
    let mut text = String::new();
    for (path, file, checked) in entries {
        let rust = match checked {
            Some(mut one) => {
                shared
                    .lower_compile(&mut one.program, &file, false)
                    .map_err(|e| incomplete(e, &file))?
                    .text
            }
            None => stand_in(&file),
        };

        text += &format!("{} {{\n{rust}{}}}\n", module_item(&module_name(&path)?), nested(&path));
    }

    if is_root {
        text += "#[allow(dead_code)]\npub mod carnelian_tracebacks { pub fn install() {} }\n";
    }
    renew(made, &text)?;
    Map::default().write(made)
}
