//! Where the parser goes on after a mistake.

use crate::syntax::parser::cursor::Parser;
use crate::syntax::token::Kind;

impl Parser {
    /// Goes to the line after the thing that failed, which began at token `start`, and past the
    /// block that belongs to it.
    pub fn recover(&mut self, start: usize) {
        if !self.at_line_start(start) {
            self.skip_line();
        }

        if self.here().kind == Kind::Indent {
            self.skip_block();
        }
    }

    /// Goes past the cases of a `match` that stand no deeper than it.
    pub fn recover_cases(&mut self) {
        while self.is_word("case") {
            self.skip_line();
            if self.here().kind == Kind::Indent {
                self.skip_block();
            }
        }
    }

    /// Whether the thing that failed was read to the end of a line, or failed at deeper lines.
    fn at_line_start(&self, start: usize) -> bool {
        let read_a_line = self.at > start
            && matches!(self.tokens[self.at - 1].kind, Kind::Newline | Kind::Dedent);

        read_a_line || self.here().kind == Kind::Indent
    }

    /// Steps over the rest of the line.
    fn skip_line(&mut self) {
        while !matches!(self.here().kind, Kind::Newline | Kind::End) {
            self.step();
        }
        self.eat(&Kind::Newline);
    }

    /// Steps over deeper lines, and those deeper still.
    fn skip_block(&mut self) {
        let mut deep = 0;

        while self.here().kind != Kind::End {
            match self.here().kind {
                Kind::Indent => deep += 1,
                Kind::Dedent => deep -= 1,
                _ => {}
            }
            self.step();

            if deep == 0 {
                return;
            }
        }
    }
}
