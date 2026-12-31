//! Stretches of lines in one block, for as long as something is borrowed.

use crate::homes::choosing::deciding::Deciding;
use crate::homes::held::Kind;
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

    /// Includes the end of the block, where Rust drops values with loans of their own.
    fn to_end(&self, mut range: Range) -> Range {
        let way = &self.ways[range.last];
        let block = way.last().map(|one| one.0);
        while self.ways.get(range.end).and_then(|path| path.last()).map(|one| one.0) == block {
            range.last = range.end;
            range.end = self.ends[range.last];
        }
        range
    }

    /// One range that has all lines of two.
    pub fn both(&self, one: Range, other: Range) -> Range {
        self.with(self.with(one, other.first), other.last)
    }
}

/// The outermost loop around a range in which a slot is `quiet`, or the range where there is none.
pub(super) fn widest(of: &Deciding, quiet: &[(usize, Slot)], slot: Slot, range: Range) -> Range {
    if of.kinds[slot] == Kind::Item {
        return range;
    }

    let loops = quiet.iter().filter(|(_, one)| *one == slot);
    let mut around = loops.filter_map(|(line, _)| of.blocks.around([*line]));
    around.find(|one| one.first < range.first && range.end <= one.end).unwrap_or(range)
}

/// A moved guard keeps its source open through the call that takes it by value.
fn through_call(of: &Deciding, range: Range, guard: Slot) -> Range {
    let uses =
        of.uses.iter().enumerate().filter(|(_, u)| u.wants.iter().any(|(slot, _)| *slot == guard));
    let calls = of.blocks.around(uses.map(|(line, _)| line));
    calls.map_or(range, |calls| of.blocks.both(range, calls))
}

/// A borrow lasts through its last use, including a destructor that can use the owner.
pub(super) fn used(of: &Deciding, slot: Slot) -> Option<Range> {
    let uses = of.uses.iter().enumerate();
    let uses = uses.filter(|(_, uses)| uses.wants.iter().any(|(one, _)| *one == slot));
    let fills = of.fills[slot].iter().map(|(line, _)| *line);
    let loops = of.blocks.loops.iter().copied().filter(|line| of.before[*line][slot]);
    let range = of.blocks.around(uses.map(|(line, _)| line).chain(fills).chain(loops))?;

    let kept = &of.body.slots[slot];
    let owns_borrow = kept.ty.foreign().is_some_and(|one| one.borrows && !one.is_copy);
    if owns_borrow {
        if let Step::Call { does: Does::HandsOver, into, args } = &of.lines[range.last].step {
            if args == &[slot] {
                return Some(into.map_or(range, |i| through_call(of, range, i)));
            }
        }
    }

    let released = |line: &&Line| matches!(&line.step,Step::Call{does:Does::HandsOver,into:None,args} if args==&[slot]);
    if kept.kind == crate::steps::Kind::Walk
        && of.lines[range.first..range.end].iter().any(released)
    {
        return Some(range);
    }

    if kept.kind == crate::steps::Kind::Walk
        || kept.name.is_some() && owns_borrow && of.kinds[slot] == Kind::Value
    {
        Some(of.blocks.to_end(range))
    } else {
        Some(range)
    }
}
