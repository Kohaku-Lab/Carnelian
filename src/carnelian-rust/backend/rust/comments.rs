//! The comments of a program, in the Rust that takes its place.

use std::collections::BTreeMap;

use crate::backend::rust::text::Rust;
use crate::source::SourceFile;
use crate::syntax::comments;

/// The program and its Rust, line by line.
struct Sides<'a> {
    lines: &'a [&'a str],
    written: &'a [&'a str],
    /// The line of the program that each line of Rust comes from.
    origins: &'a [Option<usize>],
}

/// A place for a comment in the Rust.
struct Place {
    /// The line that it stands above.
    above: usize,
    /// The line that stands as far from the left edge as it does.
    beside: usize,
}

/// The Rust of `file` with its comments, each beside what it stands beside in the program.
pub fn with_comments(rust: Rust, file: &SourceFile) -> Rust {
    let origins = rust.origins.iter().map(|origin| origin.map(|one| file.place(one.start).line));
    let origins: Vec<Option<usize>> = origins.collect();
    let lines: Vec<&str> = file.text.lines().collect();
    let written: Vec<&str> = rust.text.lines().collect();

    // What a file brings along for itself and for Python says nothing that the program says.
    let is_own =
        |line: &&str| !line.starts_with("mod crn {") && !line.starts_with("pub mod python {");
    let own = written.iter().take_while(|line| is_own(line)).count();
    let sides = Sides {
        lines: &lines,
        written: &written[..own],
        origins: &origins[..own.min(origins.len())],
    };
    let has_doc = rust.text.starts_with("//!");

    // Which lines stand above each line of Rust.
    let mut above: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for span in comments(&file.text) {
        let at = file.place(span.start);
        let is_first = lines[..at.line - 1].iter().all(|line| is_silent(line));
        let place = match has_doc && is_first {
            true => Place { above: 0, beside: 0 },
            false => sides.place(at.line, at.column == 1),
        };

        let beside = written.get(place.beside).copied().unwrap_or("");
        let space = &beside[..space(beside)];
        let said = file.text[span.start..span.end].trim_start_matches('#').trim();
        let line = format!("{space}// {said}").trim_end().to_owned();
        above.entry(place.above).or_default().push(line);
    }

    let mut out = Rust::default();
    for at in 0..=written.len() {
        for comment in above.get(&at).into_iter().flatten() {
            out.line(0, comment, None);
        }
        if let Some(line) = written.get(at) {
            out.line(0, line, rust.origins.get(at).copied().flatten());
        }
    }
    out
}

/// Whether a line says nothing to the compiler.
fn is_silent(line: &str) -> bool {
    line.trim().is_empty() || line.trim_start().starts_with('#')
}

impl Sides<'_> {
    /// Where a comment goes that stands on line `at` of the program.
    fn place(&self, at: usize, is_at_edge: bool) -> Place {
        // One at the left edge belongs to no declaration. Any other stays inside of its own.
        let begins = |line: &usize| begins(self.lines, *line);
        let (start, end) = match is_at_edge {
            true => (1, usize::MAX),
            false => (
                (1..=at).rev().find(begins).unwrap_or(1),
                (at + 1..=self.lines.len()).find(begins).unwrap_or(usize::MAX),
            ),
        };

        // Behind something that has no line of its own, it belongs to what that is a part of.
        let is_behind = !self.lines[at - 1].trim_start().starts_with('#');
        if is_behind && self.row_of(at).is_none() {
            let whole = (start..at).rev().find_map(|line| Some((line, self.row_of(line)?)));
            if let Some((line, row)) = whole {
                let is_block = self.lines[line - 1].trim_end().ends_with(':');
                return Place { above: row + usize::from(is_block), beside: row };
            }
        }

        // Above what comes next, unless a block ends in between.
        let comes = (at + 1..=self.lines.len()).find(|line| !is_silent(self.lines[line - 1]));
        let is_last = comes.is_some_and(|line| self.space(line) < self.space(at));
        if is_behind || !is_last {
            let next = self.known().filter(|(_, line)| (at..end).contains(line));
            if let Some((row, _)) = next.min_by_key(|(_, line)| *line) {
                return Place { above: row, beside: row };
            }
        }
        self.below(start, at, is_at_edge)
    }

    /// The place below everything that stands before line `at` in the same block.
    fn below(&self, start: usize, at: usize, is_at_edge: bool) -> Place {
        let before = || self.known().filter(|(_, line)| (start..at).contains(line));
        if is_at_edge {
            let last = before().map(|(row, _)| row).max().unwrap_or(0);
            let above = self.closed(last, 0);
            return Place { above, beside: above };
        }

        // The last thing that begins as far from the edge, with all that is in it.
        let is_beside =
            |line: &usize| !is_silent(self.lines[line - 1]) && self.space(*line) <= self.space(at);
        let begins = (start..at).rev().find(is_beside).unwrap_or(start);
        let last = before().max_by_key(|(row, line)| (*line, *row));
        let Some((last, _)) = last else { return Place { above: 0, beside: 0 } };

        let is_inside = self.space(begins) == self.space(at);
        let beside = self.row_of(begins).filter(|_| is_inside).unwrap_or(last);
        Place { above: self.closed(last, space(self.written[beside])), beside }
    }

    /// The first line of Rust behind `row` and behind the braces that close there, down to `deep`.
    fn closed(&self, row: usize, deep: usize) -> usize {
        let closes = |line: &&&str| line.trim_start().starts_with('}') && space(line) >= deep;
        row + 1 + self.written[row + 1..].iter().take_while(closes).count()
    }

    /// The first line of Rust that comes from a line of the program.
    fn row_of(&self, at: usize) -> Option<usize> {
        self.known().find(|(_, line)| *line == at).map(|(row, _)| row)
    }

    /// Each line of Rust that comes from one of the program, with that.
    fn known(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.origins.iter().enumerate().filter_map(|(row, line)| Some((row, (*line)?)))
    }

    /// How far a line of the program is from the left edge.
    fn space(&self, line: usize) -> usize {
        space(self.lines[line - 1])
    }
}

/// How far a line is from the left edge.
fn space(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// Whether a declaration begins on a line, counted from 1.
fn begins(lines: &[&str], line: usize) -> bool {
    let is_marked = line > 1 && lines[line - 2].starts_with('@');
    ["@", "class ", "def "].iter().any(|word| lines[line - 1].starts_with(word)) && !is_marked
}
