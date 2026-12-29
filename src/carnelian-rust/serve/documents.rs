//! The files that are open in the editor, with what is written in them by now.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;

use crate::cargo::Crates;
use crate::diagnostics::Diagnostic;
use crate::source::SourceFile;
use crate::syntax::format;

/// Every open file, by the address that the editor has for it.
#[derive(Default)]
pub struct Documents {
    texts: BTreeMap<String, String>,
}

impl Documents {
    /// Takes the text that a file has now.
    pub fn put(&mut self, address: &str, text: &str) {
        self.texts.insert(address.to_owned(), text.to_owned());
    }

    /// Forgets a file that was closed.
    pub fn close(&mut self, address: &str) {
        self.texts.remove(address);
    }

    /// The addresses of all open files.
    pub fn addresses(&self) -> Vec<String> {
        self.texts.keys().cloned().collect()
    }

    /// Checks a file against the others as they are in the editor. A mistake of the compiler itself gives
    /// nothing, and the server goes on.
    pub fn check(&self, address: &str) -> Option<(SourceFile, Vec<Diagnostic>)> {
        let text = self.texts.get(address)?;
        let name = path_of(address)?.to_string_lossy().replace('\\', "/");
        let file = SourceFile::new(name, text);

        let mut crates = Crates::near(&file.name);
        crates.files.opened = self.opened();
        let made = catch_unwind(AssertUnwindSafe(|| crate::compile_with(&file, &mut crates)));
        let found = made.ok()?.err().unwrap_or_default();
        Some((file, found))
    }

    /// The text of a file, and the same as it is laid out. A file with a mistake has none.
    pub fn laid_out(&self, address: &str) -> Option<(&str, String)> {
        let text = self.texts.get(address)?;
        let file = SourceFile::new(address, text);
        let made = catch_unwind(AssertUnwindSafe(|| format(&file))).ok()?.ok()?;
        let made = if text.contains("\r\n") { made.replace('\n', "\r\n") } else { made };
        Some((text, made))
    }

    /// Every open file by its path.
    fn opened(&self) -> BTreeMap<PathBuf, String> {
        let known = |(address, text): (&String, &String)| Some((path_of(address)?, text.clone()));
        self.texts.iter().filter_map(known).collect()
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
