//! The files that are open in the editor, with what is written in them by now.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;

use crate::imports::Json;
use crate::serve::index::Index;
use crate::serve::places::shown;
use crate::source::SourceFile;
use crate::syntax::format;

/// Every open file, by the address that the editor has for it.
#[derive(Default)]
pub struct Documents {
    texts: BTreeMap<String, String>,
    index: Option<Index>,
    roots: Vec<PathBuf>,
}

impl Documents {
    /// The directories the client has opened as a workspace.
    pub fn initialize(&mut self, params: &Json) {
        let folders = params.get("workspaceFolders").items();
        self.roots = folders.iter().filter_map(|f| path_of(f.get("uri").text())).collect();
        if self.roots.is_empty() {
            self.roots.extend(path_of(params.get("rootUri").text()));
        }
    }

    /// Takes the text that a file has now.
    pub fn put(&mut self, address: &str, text: &str) {
        self.texts.insert(address.to_owned(), text.to_owned());
        self.index = None;
    }

    /// Forgets a file that was closed.
    pub fn close(&mut self, address: &str) {
        self.texts.remove(address);
        self.index = None;
    }

    /// The addresses of all open files.
    pub fn addresses(&self) -> Vec<String> {
        self.texts.keys().cloned().collect()
    }

    /// Refresh imports after a save on disk.
    pub fn saved(&mut self) {
        self.index = None;
    }

    /// All requests for the current buffers share one analysis.
    fn analysis(&mut self) -> &Index {
        self.index.get_or_insert_with(|| Index::open(&self.texts))
    }

    /// The diagnostics for an open file.
    pub fn check(&mut self, address: &str) -> Option<Vec<Json>> {
        let page = self.analysis().page(address)?;
        let mut found: Vec<_> = page.diagnostics.iter().map(|one| shown(&page.file, one)).collect();
        if let Some(numbers) = &page.numbers {
            found.push(super::places::numeric_note(&page.file, numbers));
        }
        Some(found)
    }

    /// Look up information at the current cursor.
    pub fn query(&mut self, method: &str, address: &str, params: &Json) -> Json {
        if method == "textDocument/references" || method == "textDocument/documentHighlight" {
            let roots = self.roots.clone();
            let index = self.analysis();
            return index.references(method, address, params, &roots).unwrap_or(Json::Null);
        }
        self.analysis().query(method, address, params).unwrap_or(Json::Null)
    }

    /// Plan a checked rename against open buffers and the surrounding workspace.
    pub fn rename(&mut self, address: &str, params: &Json, prepare: bool) -> Result<Json, String> {
        let roots = self.roots.clone();
        self.analysis().rename(address, params, prepare, &roots)
    }

    /// The text of a file, and the same as it is laid out. A file with a mistake has none.
    pub fn laid_out(&self, address: &str) -> Option<(&str, String)> {
        let text = self.texts.get(address)?;
        let file = SourceFile::new(address, text);
        let made = catch_unwind(AssertUnwindSafe(|| format(&file))).ok()?.ok()?;
        let made = if text.contains("\r\n") { made.replace('\n', "\r\n") } else { made };
        Some((text, made))
    }
}

/// The path behind an address such as `file:///c%3A/shop/main.crn`.
pub fn path_of(address: &str) -> Option<PathBuf> {
    let path = decoded(address.strip_prefix("file://")?);

    // On Windows a drive stands behind the first `/`, in small letters from some editors.
    let mut letters = path.chars();
    let is_drive = letters.next() == Some('/')
        && letters.next().is_some_and(|one| one.is_ascii_alphabetic())
        && letters.next() == Some(':');
    match is_drive {
        true => Some(PathBuf::from(path[1..2].to_uppercase() + &path[2..])),
        false => Some(PathBuf::from(path)),
    }
}

/// A text without its `%3A` and the like.
fn decoded(text: &str) -> String {
    let (bytes, mut made, mut at) = (text.as_bytes(), Vec::new(), 0);
    while at < bytes.len() {
        let code = text.get(at + 1..at + 3).filter(|_| bytes[at] == b'%');
        match code.and_then(|code| u8::from_str_radix(code, 16).ok()) {
            Some(byte) => {
                made.push(byte);
                at += 3;
            }

            None => {
                made.push(bytes[at]);
                at += 1;
            }
        }
    }

    String::from_utf8_lossy(&made).into_owned()
}
