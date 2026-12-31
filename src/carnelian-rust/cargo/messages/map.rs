//! Which part of a `.crn` file each line of Rust comes from.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::backend::rust::{Frame, Rust};
use crate::cargo::files::renew;
use crate::source::Span;

/// The origins of the lines in a file of Rust. They stand in a file beside it.
#[derive(Default)]
pub struct Map {
    /// The `.crn` files.
    files: Vec<String>,
    /// For each line, the number of the file and the part of it.
    lines: Vec<Option<(usize, Span)>>,
    /// For each line, its resolved Carnelian traceback frame.
    frames: Vec<Option<Frame>>,
}

impl Map {
    /// Adds a line that comes from no file.
    pub fn skip(&mut self) {
        self.lines.push(None);
        self.frames.push(None);
    }

    /// Adds the lines that were made of the `.crn` file at `path`.
    pub fn add(&mut self, path: &str, rust: &Rust) {
        let file = self.files.len();
        self.files.push(path.to_owned());
        self.lines.extend(rust.origins.iter().map(|origin| origin.map(|span| (file, span))));

        let extra = rust.origins.len().saturating_sub(rust.frames.len());
        self.frames.extend(rust.frames.iter().cloned());
        self.frames.extend(std::iter::repeat_n(None, extra));
    }

    /// The origin of a line, counted from 1.
    pub fn origin(&self, line: usize) -> Option<(&str, Span)> {
        let (file, span) = (*self.lines.get(line.checked_sub(1)?)?)?;
        Some((self.files.get(file)?, span))
    }

    /// Writes it beside the file of Rust at `path`.
    pub fn write(&self, path: &Path) -> io::Result<()> {
        let mut text = format!("{}\n", self.files.len());
        self.files.iter().for_each(|file| text += &format!("{file}\n"));
        for line in &self.lines {
            text += &match line {
                Some((file, span)) => format!("{file} {} {}\n", span.start, span.end),
                None => "\n".to_owned(),
            };
        }
        renew(&beside(path), &text)
    }

    /// Writes the runtime traceback table beside the file of Rust at `path`.
    pub fn write_traceback(&self, path: &Path, suffix: &str) -> io::Result<String> {
        let text = Self::traceback_text(&[(suffix, self)]);
        renew(&path.with_extension("tb"), &text)?;
        Ok(text)
    }

    /// Formats one or more mapped Rust files into a compact traceback lookup table.
    pub fn traceback_text(sections: &[(&str, &Map)]) -> String {
        let (mut files, mut names) = (Vec::new(), Vec::new());
        let (mut file_ids, mut name_ids) = (BTreeMap::new(), BTreeMap::new());
        let mut body = String::new();

        for (suffix, map) in sections {
            body += &format!("@ {suffix}\n");
            for (at, frame) in map.frames.iter().enumerate() {
                let Some(frame) = frame else { continue };
                let file_id = intern(&mut files, &mut file_ids, &frame.file);
                let name_id = intern(&mut names, &mut name_ids, &frame.name);
                let (line, statement) = (at + 1, at + 1 - frame.above);
                body += &format!("{line} {file_id} {} {name_id} {statement}\n", frame.line);
            }
        }

        let mut text = String::new();
        files.iter().for_each(|file| text += &format!("f {file}\n"));
        names.iter().for_each(|name| text += &format!("n {name}\n"));
        text + &body
    }

    /// Reads the one beside the file of Rust at `path`, if there is one.
    pub fn read(path: &Path) -> Option<Map> {
        let text = fs::read_to_string(beside(path)).ok()?;
        let mut rest = text.lines();
        let count = rest.next()?.parse().ok()?;
        let files = rest.by_ref().take(count).map(str::to_owned).collect();

        let lines = rest.map(|line| {
            let mut numbers = line.split(' ').map(|number| number.parse().ok());
            let (file, start, end) = (numbers.next()??, numbers.next()??, numbers.next()??);
            Some((file, Span::new(start, end)))
        });
        Some(Map { files, lines: lines.collect(), frames: Vec::new() })
    }
}

/// Inserts `value` once and returns its index.
fn intern<'a>(
    all: &mut Vec<&'a str>,
    seen: &mut BTreeMap<&'a str, usize>,
    value: &'a str,
) -> usize {
    if let Some(&id) = seen.get(value) {
        return id;
    }
    let id = all.len();
    all.push(value);
    seen.insert(value, id);
    id
}

/// The file with the origins of the Rust at `path`.
fn beside(path: &Path) -> PathBuf {
    path.with_extension("map")
}
