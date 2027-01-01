//! The lines of a function in their order.

use std::ops::Range;

use crate::steps::{Line, Step};

/// All lines of a function, each before those below it.
#[derive(Default)]
pub struct Lines<'a> {
    pub all: Vec<&'a Line>,
    /// The lines that may run again after each other.
    loops: Vec<Range<usize>>,
}

impl<'a> Lines<'a> {
    /// The lines of a function.
    pub fn new(lines: &'a [Line]) -> Self {
        let mut all = Self::default();
        all.add(lines);
        all
    }

    /// Adds some lines and those below them.
    fn add(&mut self, lines: &'a [Line]) {
        for line in lines {
            let from = self.all.len();
            self.all.push(line);
            line.step.below().into_iter().for_each(|below| self.add(below));

            if matches!(line.step, Step::Loop { .. }) {
                self.loops.push(from..self.all.len());
            }
        }
    }

    /// Whether one line may run before another one, for something that begins at the lines `begins`.
    pub fn is_before(&self, one: usize, other: usize, begins: &[usize]) -> bool {
        let is_again = |all: &Range<usize>| {
            all.contains(&one)
                && all.contains(&other)
                && !begins.iter().any(|begin| all.contains(begin))
        };
        one < other || self.loops.iter().any(is_again)
    }
}
