//! The empty lines between those of a program.

use crate::syntax::layout::pieces::{Kind, Line, Row, What};

/// What a row means for the empty lines around it.
#[derive(Clone, Copy, Default)]
struct Sort {
    depth: usize,
    is_comment: bool,
    is_mark: bool,
    is_def: bool,
    is_class: bool,
    is_import: bool,
    is_export: bool,
    /// Whether deeper lines follow.
    opens: bool,
    /// Whether it goes on with what an `if` or a `try` began.
    goes_on: bool,
    /// Whether it says what something is for.
    is_doc: bool,
}

/// How many empty lines belong before each row, and which of them say what something is for.
pub fn gaps(rows: &[Row]) -> Vec<(usize, bool)> {
    let mut tracker = Tracker::default();
    for row in rows {
        let sort = tracker.sort(row);
        tracker.add(sort, row.gap);
    }
    let above = [0].into_iter().chain(tracker.made.iter().map(|one| one.after));
    let rows = above.zip(&tracker.made);
    rows.map(|(after, one)| (after + one.before, one.sort.is_doc)).collect()
}

/// A row with the empty lines that it gets.
struct Made {
    sort: Sort,
    before: usize,
    after: usize,
}

/// What stands above the row at hand.
#[derive(Default)]
struct Tracker {
    made: Vec<Made>,
    /// The functions and classes that it stands in or behind.
    open: Vec<Sort>,
    /// The first comment of those that belong to what comes next.
    comment: Option<usize>,
}

impl Tracker {
    /// What a row is.
    fn sort(&self, row: &Row) -> Sort {
        let empty = Sort { depth: row.depth, ..Sort::default() };
        let What::Code(line) = &row.what else {
            return Sort { is_comment: matches!(row.what, What::Comment(_)), ..empty };
        };
        let begins = |words: &[&str]| words.iter().any(|word| line.begins_with(word));

        Sort {
            is_mark: begins(&["@"]),
            is_def: begins(&["def", "async"]),
            is_class: begins(&["class", "struct", "enum", "trait", "implement"]),
            is_import: begins(&["from"]),
            is_export: begins(&["export"]) && is_export(line),
            opens: line.leaves.last().is_some_and(|leaf| leaf.is(":")),
            goes_on: begins(&["elif", "else", "except", "finally", "case"]),
            is_doc: is_text(line) && self.is_first(row.depth),
            ..empty
        }
    }

    /// Whether a row at this depth is the first one of a file, a class or a function.
    fn is_first(&self, depth: usize) -> bool {
        match self.made.iter().rev().find(|one| !one.sort.is_comment) {
            None => true,
            Some(one) => {
                one.sort.opens && one.sort.depth < depth && (one.sort.is_def || one.sort.is_class)
            }
        }
    }

    /// Adds a row that has so many empty lines before it now.
    fn add(&mut self, sort: Sort, gap: usize) {
        let (before, after) = self.around(sort, gap);
        let mut before = before.saturating_sub(self.made.last().map_or(0, |last| last.after));
        if self.is_behind_doc() && !sort.is_class && !sort.is_def {
            before = 1;
        }

        // The comments that belong to the next function or class.
        let at = self.made.len();
        if sort.is_comment {
            let last = self.made.last().map(|last| last.sort);
            let begins = last.is_none_or(|last| !last.is_mark && (!last.is_comment || before > 0));
            if begins && (self.comment.is_none() || before > 0) {
                self.comment = Some(at);
            }
        } else if !sort.is_mark || before > 0 {
            self.comment = None;
        }

        self.made.push(Made { sort, before, after });
    }

    /// Whether the row above is the text that says what the file is for.
    fn is_behind_doc(&self) -> bool {
        self.made.last().is_some_and(|last| last.sort.is_doc && last.sort.depth == 0)
    }

    /// How many empty lines belong before a row and behind it.
    fn around(&mut self, sort: Sort, gap: usize) -> (usize, usize) {
        let mut before = gap.min(if sort.depth == 0 { 2 } else { 1 });
        let had_gap = before > 0;

        let mut closed = None;
        while self.open.last().is_some_and(|one| one.depth >= sort.depth) {
            closed = self.open.pop();
        }
        if sort.is_def || sort.is_class {
            self.open.push(sort);
        }

        let Some(last) = self.made.last().map(|one| one.sort) else {
            return (0, 0);
        };
        if sort.is_doc && (last.is_class || last.is_def) {
            return (0, usize::from(last.is_class));
        }

        // Behind a function or a class. What only promises a method asks for nothing.
        if let Some(closed) = closed.filter(|one| one.opens || last.depth != sort.depth) {
            before = match sort.depth {
                0 if closed.depth > 0 && sort.goes_on => 1,
                0 => 2,
                _ => 1,
            };
        }

        if sort.is_mark || sort.is_def || sort.is_class {
            return (self.before_declaration(sort, last, before, had_gap), 0);
        }
        let is_over = last.is_import && !sort.is_import || last.is_export && !sort.is_export;
        (if is_over { 1 } else { before }, 0)
    }

    /// The same for a row that begins a function or a class, with its marks.
    fn before_declaration(
        &mut self,
        sort: Sort,
        last: Sort,
        before: usize,
        had_gap: bool,
    ) -> usize {
        if last.is_mark {
            return 0;
        }
        if last.depth < sort.depth && (last.is_class || last.is_def) {
            return usize::from(had_gap);
        }
        let is_promise = last.is_def && !last.opens && !had_gap;
        let wanted = if is_promise { 0 } else { 2 - sort.depth.min(1) };
        if !last.is_comment || last.depth != sort.depth || before > 0 {
            return wanted;
        }

        // Comments right above belong to it, so the empty lines stand before them.
        if let Some(at) = self.comment.filter(|at| *at > 0 && self.made[*at].before <= 1) {
            let above = &self.made[at - 1];
            if !above.sort.is_class && !above.sort.opens {
                let after = above.after;
                self.made[at].before = self.made[at].before.max(wanted).saturating_sub(after);
            }
        }
        0
    }
}

/// Whether a line is a text alone.
fn is_text(line: &Line) -> bool {
    line.leaves.len() == 1 && line.leaves[0].kind == Kind::Text
}

/// Whether a line that begins with `export` says what Python may use.
fn is_export(line: &Line) -> bool {
    line.leaves.get(1).is_some_and(|leaf| leaf.kind == Kind::Name)
}
