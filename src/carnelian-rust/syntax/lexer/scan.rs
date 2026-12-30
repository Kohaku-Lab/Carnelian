//! The walk through the text, line by line.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::source::Span;
use crate::syntax::token::{Kind, Token};

/// The place of the lexer in the text, and what it has read so far.
pub struct Lexer<'a> {
    pub text: &'a str,
    /// The offset of the next character.
    pub at: usize,
    /// How many brackets are open.
    pub open: usize,
    /// How deep each block around this line is, from the outside in.
    pub depths: Vec<usize>,
    pub tokens: Vec<Token>,
    /// What the program says to its reader alone, behind a `#`.
    pub comments: Vec<Span>,
    pub found: Vec<Diagnostic>,
}

/// The tokens of `text`, which end with `End`, and what could not be read.
pub fn lex(text: &str) -> (Vec<Token>, Vec<Diagnostic>) {
    let lexer = read(text, false);
    (lexer.tokens, lexer.found)
}

/// Where the comments of `text` stand.
pub fn comments(text: &str) -> Vec<Span> {
    read(text, false).comments
}

/// Tokens through the imports and exports at the beginning of a file.
pub fn header(text: &str) -> Vec<Token> {
    read(text, true).tokens
}

/// Read the file or just its header.
fn read(text: &str, header_only: bool) -> Lexer<'_> {
    let (tokens, comments, found) = (Vec::new(), Vec::new(), Vec::new());
    let mut lexer = Lexer { text, at: 0, open: 0, depths: vec![0], tokens, comments, found };

    while lexer.at < text.len() {
        let start = lexer.tokens.len();
        lexer.line();
        if header_only {
            match lexer.tokens.get(start).map(|t| &t.kind) {
                None | Some(Kind::Text(_)) => {}
                Some(Kind::Word(word)) if word == "from" || word == "export" => {}
                _ => break,
            }
        }
    }

    lexer.close_blocks(0, lexer.at);
    lexer.push(Kind::End, lexer.at);
    lexer
}

impl Lexer<'_> {
    /// Reads one line, together with those that open brackets join to it.
    fn line(&mut self) {
        let start = self.at;
        let space = self.take_while(is_space);

        // A line that says nothing.
        if self.next().is_none() {
            return;
        }
        if matches!(self.next(), Some('\n' | '#')) {
            self.comment();
            self.skip_line_end();
            return;
        }

        // A line that says something.
        self.indentation(start, &space);
        let is_rust = self.is_rust();
        while self.piece() {}
        if is_rust {
            self.rust(space.len());
        }
    }

    /// Steps over a comment, if one stands here.
    pub fn comment(&mut self) {
        let start = self.at;
        if self.next() == Some('#') {
            self.take_while(|one| one != '\n');
            self.comments.push(Span::new(start, self.at));
        }
    }

    /// The next character.
    pub fn next(&self) -> Option<char> {
        self.rest().chars().next()
    }

    /// The text that is still to be read.
    pub fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    /// Reads the characters for which `wanted` holds.
    pub fn take_while(&mut self, wanted: impl Fn(char) -> bool) -> String {
        let taken: String = self.rest().chars().take_while(|one| wanted(*one)).collect();
        self.at += taken.len();
        taken
    }

    /// Steps over a line end, if one stands here.
    pub fn skip_line_end(&mut self) {
        if self.next() == Some('\n') {
            self.at += 1;
        }
    }

    /// Adds a token that began at `start` and ends here.
    pub fn push(&mut self, kind: Kind, start: usize) {
        self.tokens.push(Token { kind, span: Span::new(start, self.at) });
    }

    /// Says what is wrong with the text from `start` to here.
    pub fn wrong(&mut self, start: usize, message: impl Into<String>) {
        let span = Span::new(start, self.at);
        self.found.push(Diagnostic::new(Wrong::Syntax, span, message));
    }
}

/// Whether a character only parts words.
pub fn is_space(one: char) -> bool {
    one == ' ' || one == '\t'
}
