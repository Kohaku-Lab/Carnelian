//! Which part of a `.crn` file each line of Rust comes from.

use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::backend::rust::Rust;
use crate::cargo::files::renew;
use crate::source::Span;

/// The origins of the lines in a file of Rust. They stand in a file beside it.
#[derive(Default)]
pub struct Map {
    /// The `.crn` files.
    files: Vec<String>,
    /// For each line, the number of the file and the part of it.
    lines: Vec<Option<(usize, Span)>>,
}

impl Map {
    /// Adds a line that comes from no file.
    pub fn skip(&mut self) {
        self.lines.push(None);
    }

    /// Adds the lines that were made of the `.crn` file at `path`.
    pub fn add(&mut self, path: &str, rust: &Rust) {
        let file = self.files.len();
        self.files.push(path.to_owned());
        self.lines.extend(rust.origins.iter().map(|origin| origin.map(|span| (file, span))));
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
        Some(Map { files, lines: lines.collect() })
    }
}

/// The file with the origins of the Rust at `path`.
fn beside(path: &Path) -> PathBuf {
    path.with_extension("map")
}
