//! Texts that say what a declaration is for.

use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;

impl Parser {
    /// Reads a text that stands on a line of its own, if one is here.
    pub fn doc(&mut self) -> Parsed<Option<String>> {
        if !matches!(self.here().kind, Kind::Text(_)) {
            return Ok(None);
        }

        let mut end = self.at;
        while matches!(self.tokens.get(end).map(|one| &one.kind), Some(Kind::Text(_))) {
            end += 1;
        }
        if !self.tokens.get(end).is_some_and(|next| next.kind == Kind::Newline) {
            return Ok(None);
        }

        let mut text = String::new();
        while let Kind::Text(part) = self.here().kind.clone() {
            text.push_str(&part);
            self.step();
        }
        let text = without_margin(&text);
        self.end_line()?;
        Ok(Some(text).filter(|text| !text.is_empty()))
    }
}

/// A text without the space that its lines have in common, and without empty lines around it. The first
/// line stands behind the quotes and has no such space.
fn without_margin(text: &str) -> String {
    let depth = |line: &str| line.len() - line.trim_start_matches(' ').len();
    let below = text.lines().skip(1).filter(|line| !line.trim().is_empty());
    let margin = below.map(depth).min().unwrap_or(0);

    let lines = text.lines().enumerate().map(|(at, line)| match at {
        0 => line.trim(),
        _ => line.get(margin..).unwrap_or("").trim_end(),
    });
    let lines: Vec<&str> = lines.collect();
    lines.join("\n").trim_matches('\n').to_owned()
}
