//! A Rust file while it is being written.

use crate::source::Span;

/// The text of a file, and the origin of each line.
#[derive(Clone, Debug, Default)]
pub struct Rust {
    pub text: String,
    /// For each line of `text`, the part of the `.crn` file it comes from.
    pub origins: Vec<Option<Span>>,
}

impl Rust {
    /// Adds a text that stands `deep` steps from the left edge. It may have several lines.
    pub fn line(&mut self, deep: usize, text: &str, origin: Option<Span>) {
        for line in text.split('\n') {
            if !line.is_empty() {
                self.text += &"    ".repeat(deep);
                self.text += line;
            }

            self.text.push('\n');
            self.origins.push(origin);
        }
    }
}
