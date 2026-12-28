//! A message of rustc, at the line of the `.crn` file.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::cargo::messages::json::Json;
use crate::cargo::messages::map::Map;
use crate::diagnostics::{render, Diagnostic, Kind};
use crate::source::{SourceFile, Span};

/// What a line that cargo wrote becomes.
#[derive(Debug, PartialEq)]
pub enum Shown {
    /// It is no message of cargo, but what the program wrote.
    Other,
    /// It is one that says nothing to a user.
    Nothing,
    /// The build is over. What comes behind it is from the program.
    Finished,
    /// A message for the terminal. `is_own` says that it is about Rust that the user wrote.
    Message { text: String, is_own: bool },
}

/// Reads a line that cargo wrote. The paths in it begin in `folder`.
pub fn shown(line: &str, folder: &Path) -> Shown {
    let Some(message) = Json::read(line).filter(|json| !json.get("reason").text().is_empty())
    else {
        return Shown::Other;
    };
    match message.get("reason").text() {
        "compiler-message" => {}
        "build-finished" => return Shown::Finished,
        _ => return Shown::Nothing,
    }

    let said = message.get("message");
    if said.get("level").text() == "failure-note" {
        return Shown::Nothing;
    }
    match in_program(said, folder) {
        Some((text, is_own)) => Shown::Message { text, is_own },
        None => Shown::Message { text: said.get("rendered").text().to_owned(), is_own: true },
    }
}

/// A message about a line that comes from a `.crn` file, and whether the user wrote its Rust.
fn in_program(said: &Json, folder: &Path) -> Option<(String, bool)> {
    let is_primary = |span: &&Json| span.get("is_primary") == &Json::Bool(true);
    let span = outermost(said.get("spans").items().iter().find(is_primary)?);

    let rust = folder.join(span.get("file_name").text());
    let map = Map::read(&rust)?;
    let (path, origin) = map.origin(span.get("line_start").number())?;
    let file = SourceFile::new(near(path), &fs::read_to_string(path).ok()?);
    let (place, is_own) = match exact(span, origin, &file) {
        Some(place) => (place, true),
        None => (origin, false),
    };

    // What rustc says, and what it says beside that.
    let mut message = said.get("message").text().to_owned();
    let label = span.get("label").text();
    if !label.is_empty() {
        message += &format!(": {label}");
    }

    let kind = if said.get("level").text() == "error" { Kind::Rust } else { Kind::Warning };
    let mut wrong = Diagnostic::new(kind, place, message);
    for child in said.get("children").items() {
        let text = child.get("message").text().replace('\n', " ");
        wrong = wrong.or(child.get("level").text(), text);
    }
    Some((render(&wrong, &file), is_own))
}

/// The place where a macro was called that a span is in.
fn outermost(span: &Json) -> &Json {
    match span.get("expansion") {
        Json::Null => span,
        expansion => outermost(expansion.get("span")),
    }
}

/// The part of the file that a span is about, if its line stands there as it is in Rust.
fn exact(span: &Json, origin: Span, file: &SourceFile) -> Option<Span> {
    let line = span.get("text").items().first()?.get("text").text();
    let written = file.text.get(origin.start..origin.end)?;
    if line.trim() != written.trim() || written.is_empty() {
        return None;
    }

    // Both have the same words, and may have another space before them.
    let space = |text: &str| text.chars().take_while(|one| one.is_whitespace()).count();
    let (margin, own) = (space(line), space(written));
    let offset = |column: usize| {
        let far = (column.max(1) - 1 + own).saturating_sub(margin);
        written.char_indices().nth(far).map_or(written.len(), |(at, _)| at)
    };
    let start = offset(span.get("column_start").number());
    let is_one_line = span.get("line_start") == span.get("line_end");
    let end = if is_one_line { offset(span.get("column_end").number()) } else { written.len() };
    Some(Span::new(origin.start + start, origin.start + end.max(start)))
}

/// A path as somebody in this folder would write it.
fn near(path: &str) -> String {
    let here = env::current_dir().and_then(fs::canonicalize);
    let full = fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path));

    let near = here.ok().and_then(|here| full.strip_prefix(here).map(Path::to_owned).ok());
    near.map_or(path.to_owned(), |near| near.display().to_string()).replace('\\', "/")
}
