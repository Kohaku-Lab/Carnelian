//! The one way in which a program is laid out: spaces, line ends and empty lines.

mod blanks;
mod pieces;
mod rust;
mod splitting;

use crate::diagnostics::Diagnostic;
use crate::source::SourceFile;
use crate::syntax::layout::blanks::gaps;
use crate::syntax::layout::pieces::{docs, rows, What};
use crate::syntax::layout::splitting::split;
use crate::syntax::lexer::comments;
use crate::syntax::parser::parse;
use crate::syntax::writer::write;

/// Why a program was not laid out.
#[derive(Debug)]
pub enum NoLayout {
    /// It has these mistakes.
    Wrong(Vec<Diagnostic>),
    /// It would say something else afterwards, which is a mistake of the compiler: a line, and the same then.
    Changed(String, String),
}

/// A program as it is laid out. It says the same as before.
pub fn format(file: &SourceFile) -> Result<String, NoLayout> {
    let (module, found) = parse(file);
    if !found.is_empty() {
        return Err(NoLayout::Wrong(found));
    }

    // Commas and brackets that were added can ask for other lines, so all of it is laid out once more.
    let made = laid_out(&laid_out(&file.text));

    let again = SourceFile::new(file.name.clone(), &made);
    let (after, found) = parse(&again);
    let (before, after) = (plain(&write(&module)), plain(&write(&after)));
    if let Some(one) = found.first() {
        let line = made.lines().nth(again.place(one.span.start).line - 1).unwrap_or("");
        return Err(NoLayout::Changed(one.message.clone(), line.to_owned()));
    }
    match first_other(&before, &after).or(first_other(&said(&file.text), &said(&again.text))) {
        Some((before, after)) => Err(NoLayout::Changed(before, after)),
        None => Ok(made),
    }
}

/// The first lines of two texts that are not the same.
fn first_other(one: &str, other: &str) -> Option<(String, String)> {
    let (mut lines, mut others) = (one.lines(), other.lines());
    loop {
        match (lines.next(), others.next()) {
            (None, None) => return None,
            (one, other) if one == other => {}
            (one, other) => return Some((one.unwrap_or("").into(), other.unwrap_or("").into())),
        }
    }
}

/// The lines of a program without mistakes, in order.
fn laid_out(text: &str) -> String {
    let rows = rows(text);
    let gaps = gaps(&rows);
    let mut made = String::new();

    for (row, (gap, is_doc)) in rows.into_iter().zip(gaps) {
        made += &"\n".repeat(gap);

        match row.what {
            What::Comment(said) => made += &format!("{}{said}\n", "    ".repeat(row.depth)),
            What::Rust(lines) => made += &rust::indented(&lines, row.depth),
            What::Code(mut line) => {
                if is_doc {
                    line.leaves[0].text = docs(&line.leaves[0].text, row.depth);
                }

                for line in split(line) {
                    made += &format!("{}\n", line.text());
                }
            }
        }
    }

    made
}

/// A text without spaces at the ends of its lines, and with small letters in numbers such as `0xFF`.
fn plain(text: &str) -> String {
    let mut parts = text.split("0x");
    let mut made = parts.next().unwrap_or("").to_owned();
    for part in parts {
        let end = part.find(|one: char| !one.is_ascii_hexdigit()).unwrap_or(part.len());
        made += &format!("0x{}{}", part[..end].to_lowercase(), &part[end..]);
    }
    made.lines().map(|line| line.trim_end().to_owned() + "\n").collect()
}

/// What the comments of a program say, a line for each.
fn said(text: &str) -> String {
    let words = |said: &str| said.trim_matches(['#', ' ', '\t']).to_owned() + "\n";
    comments(text).iter().map(|span| words(&text[span.start..span.end])).collect()
}

#[cfg(test)]
mod tests;
