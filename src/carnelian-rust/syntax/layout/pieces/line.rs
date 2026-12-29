//! A line that is written, or still to be split.

use crate::syntax::layout::pieces::width::width;
use crate::syntax::layout::pieces::{Kind, Leaf};

/// How wide a line may be.
pub const WIDTH: usize = 100;

/// Pieces behind each other.
#[derive(Clone, Debug, Default)]
pub struct Line {
    /// How many steps it begins from the left edge.
    pub depth: usize,
    pub leaves: Vec<Leaf>,
    /// Whether it is what stands between two brackets.
    pub is_inside: bool,
    /// Whether it is split although it is short.
    pub must_split: bool,
    /// Whether it begins with the bracket that closes a part above. Its own brackets ask for nothing.
    pub is_tail: bool,
}

impl Line {
    /// How it is written, with the comments behind it.
    pub fn text(&self) -> String {
        let mut text = "    ".repeat(self.depth);
        for (at, leaf) in self.leaves.iter().enumerate() {
            if at > 0 && leaf.has_space {
                text.push(' ');
            }
            text += &leaf.text;
        }

        for note in self.leaves.iter().flat_map(|leaf| &leaf.notes) {
            text += &format!("  {note}");
        }
        text
    }

    /// Writes the brackets that are written in these lines.
    pub fn write_as(&mut self, lines: &[Line]) {
        let all = || lines.iter().flat_map(|line| &line.leaves);
        for leaf in self.leaves.iter_mut().filter(|leaf| leaf.text.is_empty()) {
            if let Some(same) = all().find(|same| same.id == leaf.id) {
                leaf.text.clone_from(&same.text);
            }
        }
    }

    /// Whether it begins with this word.
    pub fn begins_with(&self, word: &str) -> bool {
        self.leaves.first().is_some_and(|leaf| leaf.is(word))
    }

    /// The width without the comments, when all of these stand behind a `[`.
    pub fn width_without_notes(&self) -> Option<usize> {
        let has_other = |leaf: &Leaf| !leaf.notes.is_empty() && !leaf.is("[");
        if self.leaves.iter().any(has_other) {
            return None;
        }
        let bare = |leaf: &Leaf| Leaf { notes: Vec::new(), ..leaf.clone() };
        let leaves = self.leaves.iter().map(bare).collect();
        Some(width(&Self { leaves, ..self.clone() }.text()))
    }

    /// The length of each piece, with the space before it and the comments behind it.
    pub fn lengths(&self) -> impl DoubleEndedIterator<Item = (usize, &Leaf, usize)> {
        self.leaves.iter().enumerate().map(|(at, leaf)| {
            let notes: usize = leaf.notes.iter().map(|note| width(note)).sum();
            (at, leaf, usize::from(leaf.has_space) + width(&leaf.text) + notes)
        })
    }

    /// Whether a comment with a line for itself is in it.
    pub fn has_comment(&self) -> bool {
        self.leaves.iter().any(|leaf| leaf.kind == Kind::Comment)
    }

    /// Whether a text in it goes over several lines.
    pub fn has_long_text(&self) -> bool {
        self.leaves.iter().any(|leaf| leaf.kind == Kind::Text && leaf.text.contains('\n'))
    }

    /// How well the line ends behind each piece that is not between brackets.
    pub fn breaks(&self) -> Vec<u8> {
        let mut breaks = vec![0; self.leaves.len()];
        let mut deep = 0_usize;
        // How deep the names stand that a `for` gives. They stay together.
        let mut targets: Vec<usize> = Vec::new();

        for (at, leaf) in self.leaves.iter().enumerate() {
            if leaf.kind == Kind::Close || leaf.is("in") && targets.last() == Some(&deep) {
                if leaf.kind != Kind::Close {
                    targets.pop();
                }
                deep = deep.saturating_sub(1);
            }

            if deep == 0 && leaf.kind != Kind::Comment {
                match self.leaves[..at].iter().rposition(|one| one.kind != Kind::Comment) {
                    Some(before) if leaf.before > 0 => breaks[before] = leaf.before,
                    _ => breaks[at] = breaks[at].max(leaf.behind),
                }
            }
            deep += usize::from(leaf.kind == Kind::Open || leaf.is("for"));
            if leaf.is("for") {
                targets.push(deep);
            }
        }
        breaks
    }

    /// Whether a comma before a closing bracket says that each thing gets a line of its own.
    pub fn is_spread(&self) -> bool {
        !self.is_tail && (1..self.leaves.len()).any(|at| self.is_spread_at(at))
    }

    /// The same for the closing bracket at this place.
    pub fn is_spread_at(&self, at: usize) -> bool {
        let close = &self.leaves[at];
        if close.kind != Kind::Close || at == 0 || !self.leaves[at - 1].is(",") {
            return false;
        }
        match close.text.as_str() {
            // The names of an import have brackets that are not written.
            "}" | "" => true,
            "]" if !close.is_trailer => true,
            ")" if close.is_trailer => true,
            _ => !self.is_single(at),
        }
    }

    /// Whether there is one thing between a closing bracket and its partner, with a comma that it needs.
    pub fn is_single(&self, close: usize) -> bool {
        let (mut deep, mut commas) = (0, 0);
        for leaf in self.leaves[..close].iter().rev() {
            match leaf.kind {
                Kind::Close => deep += 1,
                Kind::Open if deep == 0 => break,
                Kind::Open => deep -= 1,
                _ => commas += usize::from(deep == 0 && leaf.is(",")),
            }
        }

        let is_call = self.leaves[close].is_trailer && self.leaves[close].is(")");
        commas < 2 && !(is_call && commas == 1)
    }

    /// Whether it can stand as it is.
    pub fn is_short(&self) -> bool {
        self.is_short_for(WIDTH)
    }

    /// Whether it is no wider than this.
    pub fn is_short_for(&self, most: usize) -> bool {
        if self.has_comment() {
            return false;
        }
        let text = self.text();
        if !text.contains('\n') {
            return width(&text) <= most;
        }

        // Of a text over several lines the first and the last one count, when nothing stands beside it.
        let fits = |line: Option<&str>| line.is_none_or(|line| width(line) <= most);
        fits(text.split('\n').next()) && fits(text.rsplit('\n').next()) && !self.is_beside_text()
    }

    /// Whether something else stands between the same brackets as a text over several lines.
    fn is_beside_text(&self) -> bool {
        let mut commas = vec![false];
        let mut is_long = vec![false];

        for leaf in &self.leaves {
            match leaf.kind {
                Kind::Open => {
                    commas.push(false);
                    is_long.push(false);
                }

                Kind::Close if commas.len() > 1 => {
                    let (has_comma, long) = (commas.pop(), is_long.pop());
                    if long == Some(true) {
                        if has_comma == Some(true) {
                            return true;
                        }
                        is_long.last_mut().into_iter().for_each(|one| *one = true);
                    }
                }

                Kind::Text if leaf.text.contains('\n') => {
                    is_long.last_mut().into_iter().for_each(|one| *one = true);
                }
                _ if leaf.is(",") => commas.last_mut().into_iter().for_each(|one| *one = true),
                _ => {}
            }
        }
        false
    }
}
