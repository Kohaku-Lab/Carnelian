//! Stretches of lines in one block, for as long as something is borrowed.

use crate::steps::{Body, Does, Line, Slot, Step};

/// Lines beside each other in one block, with all that is below them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    /// The number of the first line.
    pub first: usize,
    /// The number of the last line of the block that belongs to it.
    pub last: usize,
    /// The number behind everything below that line.
    pub end: usize,
}

/// Where each line of a function stands.
pub struct Blocks {
    /// For each line, the number of the line at each depth from the outside in, itself at the end, each with
    /// the block that it is in.
    ways: Vec<Vec<(usize, usize)>>,
    /// The number behind everything below each line.
    ends: Vec<usize>,
    /// The loops.
    pub loops: Vec<usize>,
    /// The lines that the user wrote in Rust.
    pub rust: Vec<usize>,
    /// The lines that end a name for something inside of another thing, each with the slot.
    pub lets_go: Vec<(usize, Slot)>,
}

impl Range {
    /// Whether a line belongs to it.
    pub fn has(&self, line: usize) -> bool {
        self.first <= line && line < self.end
    }

    /// Whether two have lines in common.
    pub fn meets(&self, other: &Range) -> bool {
        self.first < other.end && other.first < self.end
    }
}

impl Blocks {
    /// The blocks of a function.
    pub fn new(body: &Body) -> Self {
        let mut blocks = Self {
            ways: Vec::new(),
            ends: Vec::new(),
            loops: Vec::new(),
            rust: Vec::new(),
            lets_go: Vec::new(),
        };

        blocks.collect(&body.lines, &[], &mut 0);
        blocks
    }

    /// The lines of one block and those below them.
    fn collect(&mut self, lines: &[Line], around: &[(usize, usize)], count: &mut usize) {
        let block = *count;
        *count += 1;

        for line in lines {
            let way = [around, &[(block, line.number)]].concat();
            self.ways.push(way.clone());
            self.ends.push(0);
            match &line.step {
                Step::Loop { .. } => self.loops.push(line.number),
                Step::Rust(_) => self.rust.push(line.number),
                Step::Call { does: Does::LetGo, args, .. } => {
                    self.lets_go.push((line.number, args[0]));
                }
                _ => {}
            }

            line.step.below().into_iter().for_each(|below| self.collect(below, &way, count));
            self.ends[line.number] = self.ways.len();
        }
    }

    /// The shortest range that has all of these lines, or `None` where there are none.
    pub fn around(&self, lines: impl IntoIterator<Item = usize>) -> Option<Range> {
        let mut lines = lines.into_iter();
        let begin = lines.next()?;
        let whole = Range { first: begin, last: begin, end: self.ends[begin] };
        Some(lines.fold(whole, |range, line| self.with(range, line)))
    }

    /// A range that has a line, too.
    fn with(&self, range: Range, line: usize) -> Range {
        if range.has(line) {
            return range;
        }

        // Both stand in one block at the first depth where their ways part.
        let ways = [range.first, range.last, line].map(|one| &self.ways[one]);
        let depth = (0..).find(|depth| {
            let here = ways.map(|way| way.get(*depth));
            here.contains(&None) || here[0] != here[1] || here[0] != here[2]
        });
        let depth = depth.unwrap_or_default();

        let all = ways.map(|way| way.get(depth).or(way.last()).map_or(0, |one| one.1));
        let first = all.into_iter().min().unwrap_or(range.first);
        let last = all.into_iter().max().unwrap_or(range.last);
        Range { first, last, end: self.ends[last] }
    }

    /// One range that has all lines of two.
    pub fn both(&self, one: Range, other: Range) -> Range {
        self.with(self.with(one, other.first), other.last)
    }
}
