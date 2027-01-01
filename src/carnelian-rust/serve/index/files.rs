//! One analysis of the current source and a catalogue of its imports.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use super::declarations::{symbols, Symbol};
use super::typed::Types;
use crate::cargo::Crates;
use crate::diagnostics::Diagnostic;
use crate::serve::documents::path_of;
use crate::source::SourceFile;
use crate::syntax::tree::{Import, Module, Origin};
use crate::syntax::{lex, parse, Token};

/// The source, the names written there and the types known even on an unfinished line.
pub struct Page {
    pub uri: String,
    pub file: SourceFile,
    pub symbols: Vec<Symbol>,
    pub imports: Vec<Import>,
    pub exports: Vec<String>,
    pub checked: bool,
    pub tokens: Vec<Token>,
    pub typed: Types,
    pub diagnostics: Vec<Diagnostic>,
    pub numbers: Option<String>,
}

/// All the files known for the current contents of the editor.
#[derive(Default)]
pub struct Index {
    pub pages: BTreeMap<PathBuf, Page>,
}

impl Page {
    /// Record declarations and imports from the syntax tree before checking.
    pub(super) fn parse(uri: String, file: SourceFile) -> (Self, Module) {
        let (mut module, diagnostics) = parse(&file);
        if !diagnostics.is_empty() {
            module = recovered(&file, &diagnostics, module);
        }

        let symbols = symbols(&file, &module);
        let imports = module.imports.clone();
        let tokens = lex(&file.text).0;
        let typed = Types::default();
        let names = module.exports.iter().flat_map(|e| &e.names);
        let exports = names.map(|name| name.text.clone()).collect();
        let page = Self {
            uri,
            file,
            symbols,
            imports,
            exports,
            checked: false,
            numbers: None,
            tokens,
            typed,
            diagnostics,
        };
        (page, module)
    }

    /// Check the file against the exact versions currently in the editor.
    pub(super) fn check(&mut self, module: &Module, opened: &BTreeMap<PathBuf, String>) {
        let _ = catch_unwind(AssertUnwindSafe(|| self.analyze(module, opened)));
    }

    /// Keep partial type information but never offer edits across a syntax error.
    fn analyze(&mut self, module: &Module, opened: &BTreeMap<PathBuf, String>) {
        let mut crates = Crates::near(&self.file.name);
        crates.files.opened = opened.clone();
        self.typed.numbers = crates.numbers().unwrap_or_default();
        self.numbers = crates.description().map(|n| format!("{n} ({})", crates.numeric_source()));
        let crate::Read { program, found, .. } = crate::analyze(&self.file, module, &mut crates);
        if self.diagnostics.is_empty() {
            self.diagnostics = found;
        } else {
            self.diagnostics = crates.with_manifest_error(std::mem::take(&mut self.diagnostics));
        }

        let symbols = self.symbols.iter().flat_map(|s| std::iter::once(s).chain(&s.members));
        let scopes = symbols.map(|s| (s.name.span.start, s.extent)).collect();
        self.typed.add(&self.file, &program, &scopes);
        self.checked = true;
    }

    /// The source path behind a relative or standard import.
    pub fn imported(&self, import: &Import) -> Option<PathBuf> {
        let mut folder = match import.origin {
            Origin::Rust => return None,
            Origin::Std => PathBuf::from("std"),
            Origin::Near(up) => Path::new(&self.file.name).ancestors().nth(up + 1)?.to_owned(),
        };
        folder.extend(import.path.iter().map(|part| &part.text));
        Some(folder.with_extension("crn"))
    }
}

impl Index {
    /// Analyze open files and read the declarations of the other files they import.
    pub fn open(texts: &BTreeMap<String, String>) -> Self {
        let mut index = Self::default();
        let opened = texts.iter().filter_map(|(uri, text)| Some((path_of(uri)?, text.clone())));
        let opened = opened.collect();
        for (uri, text) in texts {
            let Some(path) = path_of(uri) else { continue };
            let file = SourceFile::new(path.to_string_lossy().replace('\\', "/"), text);
            let (mut page, module) = Page::parse(uri.clone(), file);
            page.check(&module, &opened);
            index.pages.insert(path, page);
        }

        index.dependencies();
        index
    }

    /// Load imports once per path, giving unsaved buffers precedence over disk.
    fn dependencies(&mut self) {
        let mut pending: Vec<_> = self.pages.keys().cloned().collect();
        while let Some(path) = pending.pop() {
            let page = &self.pages[&path];
            let imports: Vec<_> = page.imports.iter().filter_map(|i| page.imported(i)).collect();

            for other in imports {
                if self.pages.contains_key(&other) {
                    continue;
                }
                if let Some(source) = source(&other) {
                    let uri = uri_of(&other);
                    self.pages.insert(other.clone(), Page::parse(uri, source).0);
                    pending.push(other);
                }
            }
        }
    }

    /// The page behind an editor URI.
    pub fn page(&self, address: &str) -> Option<&Page> {
        self.pages.get(&path_of(address)?)
    }
}

/// The text on disk or embedded in the compiler.
fn source(path: &Path) -> Option<SourceFile> {
    if let Ok(key) = path.strip_prefix("std") {
        let key = key.with_extension("").to_string_lossy().replace('\\', "/");
        return crate::stdlib::source(&key);
    }
    let text = std::fs::read_to_string(path).ok()?;
    Some(SourceFile::new(path.to_string_lossy().replace('\\', "/"), &text))
}

/// An escaped URI for an imported file not already open in the editor.
pub(super) fn uri_of(path: &Path) -> String {
    let name = path.to_string_lossy().replace('\\', "/");
    if !path.is_absolute() {
        return format!("carnelian:/{name}");
    }
    let mut uri = if name.starts_with('/') { "file://" } else { "file:///" }.to_owned();

    for byte in name.bytes() {
        match byte {
            b'/' | b'-' | b'.' | b'_' | b'~' | b':' => uri.push(byte as char),
            c if c.is_ascii_alphanumeric() => uri.push(c as char),
            c => uri.push_str(&format!("%{c:02X}")),
        }
    }
    uri
}

/// Recover declarations after an incomplete line without shifting any byte offsets.
fn recovered(file: &SourceFile, found: &[Diagnostic], original: Module) -> Module {
    let mut text = file.text.clone();
    let mut lines = Vec::new();
    for error in found {
        let start = error.span.start.min(text.len());
        let begin = text[..start].rfind('\n').map_or(0, |i| i + 1);
        let end = text[start..].find('\n').map_or(text.len(), |i| start + i);
        let line = &text[begin..end];
        if line.starts_with([' ', '\t']) {
            lines.push((begin + line.len() - line.trim_start().len(), end));
        }
    }

    for (start, end) in lines {
        if end > start {
            text.replace_range(start..end, &format!("{:<width$}", "0", width = end - start));
        }
    }
    let (repaired, _) = parse(&SourceFile::new(&file.name, &text));
    if repaired.items.len() > original.items.len() {
        repaired
    } else {
        original
    }
}
