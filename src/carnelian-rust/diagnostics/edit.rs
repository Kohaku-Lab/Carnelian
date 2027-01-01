//! The changes of a file that make a repair.

use crate::source::Span;

/// What a repair does to the text of a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Edit {
    /// What is written at each place, which may be between two characters.
    pub changes: Vec<(Span, String)>,
    /// Whether the lines do afterwards what they do in Python as they are. Where they do not, somebody has to choose.
    pub keeps: bool,
}

impl Edit {
    /// The text with these changes, or `None` where a place is not in it or two of them meet.
    pub fn apply(&self, text: &str) -> Option<String> {
        let mut changes: Vec<_> = self.changes.iter().collect();
        changes.sort_by_key(|(span, _)| (span.start, span.end));

        let mut made = String::with_capacity(text.len());
        let mut done = 0;
        for (span, new) in changes {
            made.push_str(text.get(done..span.start)?);
            text.get(span.start..span.end)?;
            made.push_str(new);
            done = span.end;
        }
        made.push_str(text.get(done..)?);
        Some(made)
    }
}
