//! A Rust file while it is being written.

use crate::form::rust::Pointers;
use crate::source::Span;

/// The Carnelian file, line, and function name for a line of Rust.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub file: String,
    pub line: usize,
    pub name: String,
    /// How many lines of Rust above this one its statement begins.
    pub above: usize,
}

/// The text of a file, and the origin of each line.
#[derive(Clone, Debug, Default)]
pub struct Rust {
    pub text: String,
    /// Byte ranges with their own Rust names, supplied verbatim by the author.
    pub verbatim: Vec<std::ops::Range<usize>>,
    /// For each line of `text`, the part of the `.crn` file it comes from.
    pub origins: Vec<Option<Span>>,
    /// For each line of `text`, its resolved Carnelian traceback frame.
    pub frames: Vec<Option<Frame>>,
    /// What the pointers in it are.
    pub pointers: Pointers,
    scope: Option<String>,
    scopes: Vec<Option<String>>,
    /// For each line, how many lines above it its statement begins.
    above: Vec<usize>,
}

/// Stands on both sides of the origin behind a line of a value. A text of the program has it escaped.
const MARK: char = '\u{1}';

impl Rust {
    /// Adds an attribute above what comes next, if there is one.
    pub fn attribute(&mut self, deep: usize, text: &str, origin: Option<Span>) {
        if !text.is_empty() {
            self.line(deep, text.trim_end(), origin);
        }
    }

    /// Adds a text that stands `deep` steps from the left edge. It may have several lines, and one that says itself
    /// where it comes from keeps that.
    pub fn line(&mut self, deep: usize, text: &str, origin: Option<Span>) {
        for (above, line) in text.split('\n').enumerate() {
            let (line, own) = parted(line);
            let origin = own.or(origin);

            if !line.is_empty() {
                self.text += &"    ".repeat(deep);
                self.text += line;
            }

            self.text.push('\n');
            self.origins.push(origin);
            self.above.push(above);
            self.scopes.push(origin.and_then(|_| self.scope.clone()));
            if !self.frames.is_empty() {
                self.frames.push(None);
            }
        }
    }

    /// A line of Rust in which the author chooses the names in scope.
    pub fn verbatim_line(&mut self, deep: usize, text: &str, origin: Option<Span>) {
        let start = self.text.len();
        self.line(deep, text, origin);
        self.verbatim.push(start..self.text.len());
    }

    /// The text for a place inside a value, where each line says behind it where it comes from.
    pub fn marked(&self) -> String {
        let lines = self.text.lines().zip(&self.origins);
        let lines = lines.map(|(line, origin)| match origin {
            Some(at) if !line.is_empty() && *at != Span::default() => {
                format!("{line}{MARK}{}:{}{MARK}\n", at.start, at.end)
            }
            _ => format!("{line}\n"),
        });
        lines.collect()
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
        self.above.extend(other.above);
    }

    /// Resolves every scoped line to its `(file, line, name)` traceback frame.
    pub fn resolve_frames(&mut self, resolve: impl Fn(Span) -> (String, usize)) {
        self.frames = self
            .origins
            .iter()
            .zip(&self.scopes)
            .zip(&self.above)
            .map(|((origin, scope), above)| {
                let (span, name) = ((*origin)?, scope.as_ref()?);
                let (file, line) = resolve(span);
                Some(Frame { file, line, name: name.clone(), above: *above })
            })
            .collect();
    }
}

/// A line without the origin behind it, and that origin.
fn parted(line: &str) -> (&str, Option<Span>) {
    let parts = line.strip_suffix(MARK).and_then(|line| line.rsplit_once(MARK));
    let Some((line, at)) = parts else {
        return (line, None);
    };

    let at = at
        .split_once(':')
        .and_then(|(start, end)| Some(Span::new(start.parse().ok()?, end.parse().ok()?)));
    (line, at)
}
