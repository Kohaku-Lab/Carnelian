//! Where a stop says that it was.

use crate::form::rust::{Expr, LineAt};
use crate::program::CopiedSpan;
use crate::source::{SourceFile, Span};

/// The file of a program, with the lines that came into it from others.
#[derive(Clone, Copy)]
pub struct Places<'a> {
    pub file: &'a SourceFile,
    pub copied: &'a [CopiedSpan],
    /// Whether nobody keeps the `.crn` file, so that no message may name it.
    pub stands_alone: bool,
}

impl<'a> Places<'a> {
    /// The place of a stop, for a call of a helper.
    pub fn line(&self, span: Span) -> Expr {
        if self.stands_alone {
            return Expr::Line(None);
        }

        let (file, line) = self.find(span);
        let is_mixed = self.copied.iter().any(|one| one.has_foreign(&self.file.name));
        Expr::Line(Some(match is_mixed {
            true => LineAt::From(file.name.clone(), line),
            false => LineAt::Same(line),
        }))
    }

    /// The same as the beginning of a message, in a template.
    pub fn said(&self, span: Span) -> String {
        if self.stands_alone {
            return String::new();
        }
        let (file, line) = self.find(span);
        format!("{}:{line}: ", file.name.replace('{', "{{").replace('}', "}}"))
    }

    /// The place alone, as a text that a function gets.
    pub fn site(&self, span: Span) -> String {
        self.said(span).trim_end_matches(": ").to_owned()
    }

    /// What stands in a part of the program.
    pub fn written(&self, span: Span) -> String {
        let (file, span) = self.origin(span);
        file.text[span.start..span.end].to_owned()
    }

    /// Whether moving a call preserves its location in a traceback.
    pub fn same_line(&self, one: Span, other: Span) -> bool {
        let (file, line) = self.find(one);
        let (other, at) = self.find(other);
        file.name == other.name && line == at
    }

    /// Whether two parts of the program have a line in common.
    pub fn meet(&self, one: Span, other: Span) -> bool {
        let lines = |span: Span| {
            let (file, span) = self.origin(span);
            (&file.name, file.place(span.start).line, file.place(span.end).line)
        };
        let ((file, first, last), (of, start, end)) = (lines(one), lines(other));
        file == of && first <= end && start <= last
    }

    /// Where a part of the program says a name, each time.
    pub fn names_in(&self, span: Span, name: &str) -> Vec<Span> {
        let text = self.written(span);
        let is_word = |one: char| one.is_alphanumeric() || one == '_';
        let is_whole = |at: usize| {
            !text[..at].ends_with(|one| is_word(one) || one == '.')
                && !text[at + name.len()..].starts_with(is_word)
        };

        let all = text.match_indices(name).filter(|(at, _)| is_whole(*at));
        all.map(|(at, _)| Span::new(span.start + at, span.start + at + name.len())).collect()
    }

    /// The file and the line that a part of the program comes from.
    fn find(&self, span: Span) -> (&'a SourceFile, usize) {
        let (file, span) = self.origin(span);
        (file, file.place(span.start).line)
    }

    /// The file that a part of the program was written in, and where.
    fn origin(&self, span: Span) -> (&'a SourceFile, Span) {
        let found = self.copied.iter().find_map(|one| one.resolve(span));
        found.unwrap_or((self.file, span))
    }
}
