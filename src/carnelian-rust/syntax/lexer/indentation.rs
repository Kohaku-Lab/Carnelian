//! The space before a line, as the start and the end of blocks.

use crate::syntax::lexer::scan::Lexer;
use crate::syntax::token::Kind;

/// The columns a tab counts for.
const TAB: usize = 4;

impl Lexer<'_> {
    /// Opens and closes blocks for a line that begins with `space`.
    pub fn indentation(&mut self, start: usize, space: &str) {
        if space.contains('\t') {
            self.wrong(start, "a tab before the first word; indent with four spaces");
        }
        let deep = space.chars().map(|one| if one == '\t' { TAB } else { 1 }).sum();

        if deep > self.depth() {
            self.depths.push(deep);
            self.push(Kind::Indent, start);
        }
        self.close_blocks(deep, start);

        if deep != self.depth() {
            self.wrong(start, "this line is as deep as no line above it");
        }
    }

    /// Ends every block that is deeper than `deep`.
    pub fn close_blocks(&mut self, deep: usize, start: usize) {
        while deep < self.depth() {
            self.depths.pop();
            self.push(Kind::Dedent, start);
        }
    }

    /// How deep the innermost block is.
    fn depth(&self) -> usize {
        self.depths[self.depths.len() - 1]
    }
}
