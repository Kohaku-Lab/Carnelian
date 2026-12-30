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

    /// What stands in a part of the program.
    pub fn written(&self, span: Span) -> String {
        let found = self.copied.iter().find_map(|one| one.resolve(span));
        let (file, span) = found.unwrap_or((self.file, span));
        file.text[span.start..span.end].to_owned()
    }

    /// The file and the line that a part of the program comes from.
    fn find(&self, span: Span) -> (&'a SourceFile, usize) {
        let found = self.copied.iter().find_map(|one| one.resolve(span));
        let (file, span) = found.unwrap_or((self.file, span));
        (file, file.place(span.start).line)
    }
}
