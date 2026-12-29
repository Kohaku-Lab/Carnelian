//! Splitting what stands between brackets: at commas, at operators, and at comments.

use crate::syntax::layout::pieces::{Kind, Leaf, Line, COMMA, DOT};

/// Splits a line at each delimiter of the kind that parts most.
pub fn at_delimiters(line: &Line, _: bool) -> Option<Vec<Line>> {
    let last = line.leaves.len().checked_sub(1)?;
    let breaks = line.breaks();
    let most = breaks[..last].iter().copied().max().filter(|well| *well > 0)?;

    // One `.name` alone looks wrong below its owner.
    if most == DOT && breaks.iter().filter(|well| **well == DOT).count() == 1 {
        return None;
    }

    let mut leaves = line.leaves.clone();
    for at in 0..last {
        if breaks[at] == most && most != COMMA {
            let notes = std::mem::take(&mut leaves[at + 1].notes);
            leaves[at].notes.extend(notes);

            // A `**` that begins a line stands apart from what follows.
            if let Some(next) = leaves.get_mut(at + 2).filter(|_| line.leaves[at + 1].is("**")) {
                next.has_space = true;
            }
        }
    }

    let mut lines = Lines::of(line);
    let end = leaves.iter().rposition(|leaf| leaf.kind != Kind::Comment);
    let is_whole = !closes_more(line);
    for (at, leaf) in leaves.iter().enumerate() {
        lines.add(leaf.clone());

        // The last of several things gets a comma, too.
        if Some(at) == end && most == COMMA && is_whole && !leaf.is(",") {
            lines.add(comma(line));
        }
        if breaks[at] == most {
            lines.end();
        }
    }
    Some(lines.all())
}

/// Splits a line at each comment with a line for itself.
pub fn at_comments(line: &Line, _: bool) -> Option<Vec<Line>> {
    if !line.has_comment() {
        return None;
    }
    let mut lines = Lines::of(line);
    line.leaves.iter().for_each(|leaf| lines.add(leaf.clone()));
    Some(lines.all())
}

/// A comma for the end of a line.
pub fn comma(line: &Line) -> Leaf {
    let next = line.leaves.iter().map(|leaf| leaf.id).max().unwrap_or(0) + 1;
    Leaf { behind: COMMA, ..Leaf::new(next, Kind::Mark, ",") }
}

/// Whether a line has a closing bracket whose partner stands in a line above.
fn closes_more(line: &Line) -> bool {
    let mut deep = 0;
    line.leaves.iter().any(|leaf| {
        match leaf.kind {
            Kind::Open => deep += 1,
            Kind::Close => deep -= 1,
            _ => {}
        }
        deep < 0
    })
}

/// Lines that are put together piece by piece.
struct Lines {
    all: Vec<Line>,
    here: Line,
    deep: isize,
}

impl Lines {
    /// No line yet, where each will be like this one.
    fn of(line: &Line) -> Self {
        let here = Line { depth: line.depth, is_inside: line.is_inside, ..Line::default() };
        Self { all: Vec::new(), here, deep: 0 }
    }

    /// Adds a piece. A comment outside of brackets has its line for itself.
    fn add(&mut self, leaf: Leaf) {
        let is_comment = leaf.kind == Kind::Comment;
        let is_behind = self.here.leaves.last().is_some_and(|last| last.kind == Kind::Comment);
        if self.deep == 0 && (is_comment || is_behind) {
            self.end();
        }
        match leaf.kind {
            Kind::Open => self.deep += 1,
            Kind::Close => self.deep -= 1,
            _ => {}
        }
        self.here.leaves.push(leaf);
    }

    /// Ends the line, unless there is nothing in it.
    fn end(&mut self) {
        let next = Line { leaves: Vec::new(), ..self.here };
        let line = std::mem::replace(&mut self.here, next);
        if !line.leaves.is_empty() {
            self.all.push(line);
        }
        self.deep = 0;
    }

    /// All lines.
    fn all(mut self) -> Vec<Line> {
        self.end();
        self.all
    }
}
