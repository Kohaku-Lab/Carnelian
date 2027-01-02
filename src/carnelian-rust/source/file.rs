//! A source file, and the lines in it.

/// The name of a file as the user wrote it, and its text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SourceFile {
    pub name: String,
    pub text: String,
    /// A closed calculation whose caller can repeat it in Python on a stop.
    pub(crate) python: bool,
    /// The offset at which each line starts.
    starts: Vec<usize>,
}

/// A line and a column as an editor shows them: both from 1, the column in characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub line: usize,
    pub column: usize,
}

impl SourceFile {
    /// Takes the text of a file, with `\n` for every line end and without a byte order mark.
    pub fn new(name: impl Into<String>, text: &str) -> Self {
        let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");

        let after_line_ends = text.match_indices('\n').map(|(at, _)| at + 1);
        let starts = std::iter::once(0).chain(after_line_ends).collect();

        Self { name: name.into(), text, starts, python: false }
    }

    /// The line and column of an offset.
    pub fn place(&self, offset: usize) -> Place {
        let line = self.starts.partition_point(|start| *start <= offset);

        let before = &self.text[self.starts[line - 1]..offset.min(self.text.len())];
        let column = before.chars().count() + 1;

        Place { line, column }
    }

    /// The text of a line, counted from 1, without its line end.
    pub fn line(&self, line: usize) -> &str {
        let start = self.starts[line - 1];
        let end = self.starts.get(line).map_or(self.text.len(), |next| next - 1);

        &self.text[start..end]
    }
}
