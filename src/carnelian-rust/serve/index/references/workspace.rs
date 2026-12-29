//! Read workspace callers and check the boundary with hand-written Rust.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::serve::index::files::{uri_of, Index, Page};
use crate::source::SourceFile;
use crate::syntax::{lex, Kind, Texts, Token};

impl Index {
    /// Search workspace source files on demand; an open buffer always takes precedence.
    pub(super) fn importers(&self, source: &Page, roots: &[PathBuf], mut visit: impl FnMut(&Page)) {
        let target = Path::new(&source.file.name);
        let Some(stem) = target.file_stem().and_then(|name| name.to_str()) else { return };
        let opened = self
            .pages
            .iter()
            .filter(|(path, _)| path.is_absolute())
            .map(|(path, page)| (path.clone(), page.file.text.clone()))
            .collect();

        for path in files(roots)
            .unwrap_or_default()
            .into_iter()
            .filter(|path| path.extension().is_some_and(|ext| ext == "crn"))
        {
            if self.pages.contains_key(&path) {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else { continue };
            if !text.contains(stem) || !text.contains("import") {
                continue;
            }

            let file = SourceFile::new(path.to_string_lossy().replace('\\', "/"), &text);
            let (mut page, module) = Page::parse(uri_of(&path), file);
            if page.imports.iter().any(|i| page.imported(i).as_deref() == Some(target)) {
                page.check(&module, &opened);
                visit(&page);
            }
        }
    }
}

/// Workspace paths in a stable order, excluding hidden folders, links and build output.
fn files(roots: &[PathBuf]) -> Result<BTreeSet<PathBuf>, String> {
    let mut folders = roots.to_vec();
    let mut found = BTreeSet::new();
    while let Some(folder) = folders.pop() {
        let error = |e: std::io::Error| format!("Cannot inspect {}: {e}", folder.display());
        for entry in fs::read_dir(&folder).map_err(error)? {
            let entry = entry.map_err(error)?;
            let kind = entry.file_type().map_err(error)?;
            let path = entry.path();
            if kind.is_file() && path.extension().is_some_and(|ext| ext == "crn" || ext == "rs") {
                found.insert(path);
            }

            if kind.is_dir() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if !name.starts_with('.')
                    && !matches!(&*name, "target" | "node_modules" | "__pycache__")
                {
                    folders.push(entry.path());
                }
            }
        }
    }
    Ok(found)
}

/// The current source of each file in the import graph and the Rust files beside them.
pub(super) struct Workspace {
    pub texts: BTreeMap<String, String>,
    rust: Vec<PathBuf>,
    blocks: Vec<String>,
}

impl Workspace {
    /// Gather the connected Carnelian files, including importers not open in the editor.
    pub fn gather(index: &Index, source: &Page, roots: &[PathBuf]) -> Result<Self, String> {
        let mut paths = files(roots)?;
        paths.extend(index.pages.iter().filter(|(_, p)| p.checked).map(|(path, _)| path.clone()));
        let mut sources = BTreeMap::new();
        let mut edges: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
        let mut blocks = Vec::new();
        let mut rust = Vec::new();

        for path in paths {
            if path.extension().is_some_and(|ext| ext == "rs") {
                rust.push(path);
                continue;
            }
            let (uri, text) = match index.pages.get(&path).filter(|p| p.checked) {
                Some(page) => (page.uri.clone(), page.file.text.clone()),
                None => {
                    (uri_of(&path), SourceFile::new(path.to_string_lossy(), &read(&path)?).text)
                }
            };

            let (tokens, _) = lex(&text);
            for (i, token) in tokens.iter().enumerate() {
                if let Kind::Rust(body) = &token.kind {
                    blocks.push(body.clone());
                } else if matches!(&token.kind, Kind::Word(s) if s == "from") {
                    if let Some(other) = relative(&path, &tokens[i + 1..]) {
                        edges.entry(path.clone()).or_default().push(other.clone());
                        edges.entry(other).or_default().push(path.clone());
                    }
                }
            }

            sources.insert(path, (uri, text));
        }

        let mut texts = BTreeMap::new();
        let mut pending = vec![PathBuf::from(&source.file.name)];
        while let Some(path) = pending.pop() {
            let Some((uri, text)) = sources.remove(&path) else { continue };
            pending.extend(edges.remove(&path).unwrap_or_default());
            texts.insert(uri, text);
        }
        Ok(Self { texts, rust, blocks })
    }

    /// Refuse to change a name referenced by hand-written Rust.
    pub fn check_rust(&self, names: &BTreeSet<String>) -> Result<(), String> {
        for path in &self.rust {
            if let Some(name) = mentions([read(path)?.as_str()], names) {
                return Err(format!("Rust code in {} uses `{name}`.", path.display()));
            }
        }

        if let Some(name) = mentions(self.blocks.iter().map(String::as_str), names) {
            return Err(format!("A rust: block uses `{name}`."));
        }
        Ok(())
    }
}

/// Read a workspace source or explain why its uses cannot be checked.
fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))
}

/// Relative import paths, including a complete path on a broken import line.
fn relative(path: &Path, tokens: &[Token]) -> Option<PathBuf> {
    let mut parts = tokens.iter().map(|t| &t.kind).peekable();
    let mut up = 0;
    while let Some(Kind::Mark(mark @ ("." | "..."))) = parts.peek() {
        up += mark.len();
        parts.next();
    }
    if up == 0 {
        return None;
    }

    let mut other = path.ancestors().nth(up)?.to_owned();
    loop {
        let Kind::Word(name) = parts.next()? else { return None };
        other.push(name);
        if parts.next() != Some(&Kind::Mark(".")) {
            return Some(other.with_extension("crn"));
        }
    }
}

/// Rust identifiers, including captures such as `println!("{units}")`.
fn mentions<'a>(
    blocks: impl IntoIterator<Item = &'a str>,
    names: &BTreeSet<String>,
) -> Option<String> {
    let mut code = Texts::new();
    let mut found = None;
    for line in blocks.into_iter().flat_map(str::lines) {
        code.visit(line, |word| {
            if names.contains(word) {
                found = Some(word.to_owned());
            }
        });
        if found.is_some() {
            return found;
        }

        for capture in line.split('{').skip(1) {
            let word = capture.split(|c: char| c != '_' && !c.is_alphanumeric()).next()?;
            if names.contains(word) {
                return Some(word.to_owned());
            }
        }
    }
    None
}
