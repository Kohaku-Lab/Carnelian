//! A Rust file while it is being written.

use crate::form::rust::Pointers;
use crate::source::Span;

/// The Carnelian file, line, and function name for a line of Rust.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub file: String,
    pub line: usize,
    pub name: String,
}

/// The text of a file, and the origin of each line.
#[derive(Clone, Debug, Default)]
pub struct Rust {
    pub text: String,
    /// For each line of `text`, the part of the `.crn` file it comes from.
    pub origins: Vec<Option<Span>>,
    /// For each line of `text`, its resolved Carnelian traceback frame.
    pub frames: Vec<Option<Frame>>,
    /// What the pointers in it are.
    pub pointers: Pointers,
    scope: Option<String>,
    scopes: Vec<Option<String>>,
}

impl Rust {
    /// Adds a text that stands `deep` steps from the left edge. It may have several lines.
    pub fn line(&mut self, deep: usize, text: &str, origin: Option<Span>) {
        for line in text.split('\n') {
            if !line.is_empty() {
                self.text += &"    ".repeat(deep);
                self.text += line;
            }

            self.text.push('\n');
            self.origins.push(origin);
            self.scopes.push(origin.and_then(|_| self.scope.clone()));
            if !self.frames.is_empty() {
                self.frames.push(None);
            }
        }
    }

    /// Runs `write` while attributing mapped lines to `name`.
    pub fn in_scope(&mut self, name: &str, write: impl FnOnce(&mut Self)) {
        if name.is_empty() {
            return write(self);
        }
        let before = self.scope.replace(name.to_owned());
        write(self);
        self.scope = before;
    }

    /// Appends another buffer's lines, origins, and function scopes.
    pub fn append(&mut self, other: Rust) {
        self.text.push_str(&other.text);
        self.origins.extend(other.origins);
        self.scopes.extend(other.scopes);
    }

    /// Resolves every scoped line to its `(file, line, name)` traceback frame.
    pub fn resolve_frames(&mut self, resolve: impl Fn(Span) -> (String, usize)) {
        self.frames = self
            .origins
            .iter()
            .zip(&self.scopes)
            .map(|(origin, scope)| {
                let (span, name) = ((*origin)?, scope.as_ref()?);
                let (file, line) = resolve(span);
                Some(Frame { file, line, name: name.clone() })
            })
            .collect();
    }
}
