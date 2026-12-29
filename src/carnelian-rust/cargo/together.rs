//! The files of a program in one file of Rust, each as a module where its folder says.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::{fs, io};

use crate::backend::rust::Rust;
use crate::cargo::files::module_name;
use crate::cargo::messages::Map;
use crate::lower::name;

/// The Rust of a program, with the way to its first file.
pub struct Together {
    pub text: String,
    pub map: Map,
    /// `program`, or that with the modules that lead to the first file.
    pub main: String,
}

/// The modules in a folder.
#[derive(Default)]
struct Folder<'a> {
    files: BTreeMap<String, (&'a Path, &'a Rust)>,
    folders: BTreeMap<String, Folder<'a>>,
}

/// Puts the first file of a program and the others that it needs together. A file alone is the module
/// itself.
pub fn together(first: (&Path, &Rust), others: &[(PathBuf, Rust)]) -> io::Result<Together> {
    let (mut text, mut map) = (String::new(), Map::default());
    if others.is_empty() {
        map.add(&shown(first.0), first.1);
        return Ok(Together { text: first.1.text.clone(), map, main: "program".to_owned() });
    }

    // The folder that all of them are in.
    let files = || others.iter().map(|(path, rust)| (path.as_path(), rust)).chain([first]);
    let mut shared = parts(first.0);
    for (path, _) in files() {
        let own = parts(path);
        let count = shared.iter().zip(&own).take_while(|(one, other)| one == other).count();
        shared.truncate(count);
    }

    let mut root = Folder::default();
    for (path, rust) in files() {
        let mut folder = &mut root;
        for part in &parts(path)[shared.len()..] {
            folder = folder.folders.entry(part.clone()).or_default();
        }
        folder.files.insert(module_name(path)?, (path, rust));
    }
    write(&root, &mut text, &mut map);

    let folders = parts(first.0);
    let way = folders[shared.len()..].iter().map(|part| name(part));
    let way = std::iter::once("program".to_owned()).chain(way).chain([module_name(first.0)?]);
    Ok(Together { text, map, main: way.collect::<Vec<String>>().join("::") })
}

/// The folders that lead to a file.
fn parts(path: &Path) -> Vec<String> {
    let folders = path.parent().into_iter().flat_map(Path::components);
    let named = folders.filter(|part| !matches!(part, Component::CurDir));
    named.map(|part| part.as_os_str().to_string_lossy().into_owned()).collect()
}

/// Writes a module for each file of a folder, and for each folder in it.
fn write(folder: &Folder, text: &mut String, map: &mut Map) {
    for (own, (path, rust)) in &folder.files {
        *text += &format!("pub mod {own} {{\n{}}}\n", rust.text);
        map.skip();
        map.add(&shown(path), rust);
        map.skip();
    }

    for (part, inner) in &folder.folders {
        *text += &format!("pub mod {} {{\n", name(part));
        map.skip();
        write(inner, text, map);
        *text += "}\n";
        map.skip();
    }
}

/// The path of a file from the root of the disk, for a message.
fn shown(path: &Path) -> String {
    fs::canonicalize(path).unwrap_or(path.to_owned()).display().to_string()
}
