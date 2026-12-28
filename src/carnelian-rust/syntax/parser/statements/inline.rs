//! `rust:` and the lines below it.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::source::Span;
use crate::syntax::lexer::Texts;
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{RustLine, Stmt, StmtKind};

/// What is said about `rust:` between other lines.
const ALONE: &str = "`rust:` is all that a function does, so it stands alone in one";

impl Parser {
    /// Reads the body of a function up to its end, if it is written in Rust.
    pub fn rust(&mut self) -> Parsed<Option<Stmt>> {
        if !self.is_rust() {
            return Ok(None);
        }

        let start = self.here().span;
        let lines = self.rust_lines()?;
        let body = Stmt { kind: StmtKind::Rust(lines), span: start.to(self.behind()) };

        // Nothing else may stand below it.
        if !self.eat(&Kind::Dedent) && self.here().kind != Kind::End {
            self.found.push(Diagnostic::new(Wrong::Syntax, self.here().span, ALONE));
            self.lines(Self::statement);
        }
        Ok(Some(body))
    }

    /// Steps over `rust:` between other lines, and says that it cannot stand there. False when there is
    /// none.
    pub fn misplaced_rust(&mut self) -> bool {
        if !self.is_rust() {
            return false;
        }

        self.found.push(Diagnostic::new(Wrong::Syntax, self.here().span, ALONE));
        let _ = self.rust_lines();
        true
    }

    /// Reads `rust:` and the lines below it.
    fn rust_lines(&mut self) -> Parsed<Vec<RustLine>> {
        self.step();
        self.step();
        let colon = self.behind();
        self.end_line()?;

        let Kind::Rust(text) = self.here().kind.clone() else {
            let message = "`rust:` has no lines below it";
            self.found.push(Diagnostic::new(Wrong::Syntax, colon, message));
            return Ok(Vec::new());
        };

        let lines = lines(&text, self.here().span.start);
        self.step();
        self.end_line()?;
        Ok(lines)
    }

    /// Whether a line `rust:` stands here.
    fn is_rust(&self) -> bool {
        let next = |far: usize| self.tokens.get(self.at + far).map(|one| &one.kind);
        let is_word = matches!(next(0), Some(Kind::Word(word)) if word == "rust");
        is_word && next(1) == Some(&Kind::Mark(":")) && next(2) == Some(&Kind::Newline)
    }
}

/// The lines of a text that begins at `start`, without the space that all of them have. A line that
/// begins inside of a text of Rust stays as it is.
fn lines(text: &str, start: usize) -> Vec<RustLine> {
    let whole: Vec<&str> = text.split_inclusive('\n').collect();
    let mut texts = Texts::new();
    let in_text = whole.iter().map(|line| {
        let is_open = texts.is_open();
        texts.pass(line);
        is_open
    });
    let in_text: Vec<bool> = in_text.collect();

    // The space that all lines have.
    let depth = |line: &str| line.len() - line.trim_start().len();
    let code =
        whole.iter().zip(&in_text).filter(|(line, in_text)| !**in_text && !line.trim().is_empty());
    let margin = code.map(|(line, _)| depth(line)).min().unwrap_or(0);

    let mut at = start;
    let lines = whole.iter().zip(in_text).map(|(whole, in_text)| {
        let line = whole.strip_suffix('\n').unwrap_or(whole);
        let line = line.strip_suffix('\r').unwrap_or(line);
        let is_blank = !in_text && line.trim().is_empty();

        let from = if in_text { 0 } else { line.len().min(margin) };
        let line = if is_blank { "" } else { &line[from..] };
        let begin = at + from;
        at += whole.len();
        RustLine { text: line.to_owned(), in_text, span: Span::new(begin, begin + line.len()) }
    });
    lines.collect()
}
