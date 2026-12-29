//! Which brackets at the end of a line may stay together with what is behind them.

use std::collections::HashSet;

use crate::syntax::layout::pieces::{Kind, Line, WIDTH};

/// Goes from the end of a line to its beginning, and gives the closing brackets behind which it is not split: none at
/// first, and more each time.
pub struct Trailers {
    omitted: HashSet<usize>,
    lengths: Vec<usize>,
    /// How much was passed, and the place before which it goes on.
    length: usize,
    at: usize,
    is_begun: bool,
    /// The closing bracket that was given last, and is still to be passed.
    waiting: Option<usize>,
    /// The pair that it stands in or came out of.
    opening: Option<usize>,
    closing: Option<usize>,
    /// Closing brackets in that pair, and empty ones.
    inner: Vec<usize>,
}

impl Trailers {
    /// Those of a line.
    pub fn of(line: &Line) -> Self {
        let lengths: Vec<usize> = line.lengths().map(|(_, _, length)| length).collect();
        Self {
            omitted: HashSet::new(),
            length: 4 * line.depth,
            at: lengths.len(),
            lengths,
            is_begun: false,
            waiting: None,
            opening: None,
            closing: None,
            inner: Vec::new(),
        }
    }

    /// The next ones. The brackets of the line may have been written meanwhile.
    pub fn next(&mut self, line: &Line) -> Option<HashSet<usize>> {
        if !std::mem::replace(&mut self.is_begun, true) && !line.is_spread() {
            return Some(self.omitted.clone());
        }

        loop {
            if let Some(at) = self.waiting.take() {
                self.pass(line, at)?;
            }
            self.at = self.at.checked_sub(1)?;
            let at = self.at;
            let leaf = &line.leaves[at];

            self.length += self.lengths[at];
            let is_over = self.length > WIDTH || leaf.text.contains('\n');
            if is_over || leaf.kind == Kind::Comment || !leaf.notes.is_empty() {
                return self.end();
            }

            if self.opening == Some(leaf.id) {
                self.opening = None;
            } else if leaf.kind == Kind::Close {
                let is_empty = at > 0 && line.leaves[at - 1].kind == Kind::Open;
                if self.opening.is_some() && asks_for_lines(line, at) {
                    return self.end();
                }
                if self.opening.is_some() || is_empty {
                    self.inner.push(leaf.id);
                    continue;
                }

                self.waiting = Some(at);
                if let Some(closing) = self.closing {
                    self.omitted.insert(closing);
                    self.omitted.extend(self.inner.drain(..));
                    return Some(self.omitted.clone());
                }
            }
        }
    }

    /// Goes past a closing bracket, unless the split has to be there.
    fn pass(&mut self, line: &Line, at: usize) -> Option<()> {
        if asks_for_lines(line, at) {
            self.end()?;
        }
        let leaf = &line.leaves[at];
        if !leaf.text.is_empty() {
            (self.opening, self.closing) = (Some(leaf.partner), Some(leaf.id));
        }
        Some(())
    }

    /// Gives nothing any more.
    fn end<T>(&mut self) -> Option<T> {
        self.at = 0;
        None
    }
}

/// Whether a comma before a closing bracket asks for a line for each thing.
fn asks_for_lines(line: &Line, at: usize) -> bool {
    let is_list = line.leaves[at].is("]") || line.leaves[at].is("}");
    at > 0 && line.leaves[at - 1].is(",") && (is_list || !line.is_single(at))
}
