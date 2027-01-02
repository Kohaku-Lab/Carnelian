//! Every way through the steps of a function: which lines may come right behind each line.

use std::collections::HashMap;

use crate::program::Exit;
use crate::steps::{Body, Line, Make, Step, Way};

/// The lines by their numbers, with those that may come next.
pub struct Graph<'a> {
    pub lines: Vec<&'a Line>,
    pub next: Vec<Vec<usize>>,
}

/// A block that others leave, while the lines in it are gone through.
struct Around {
    /// What leads out of it, and where that goes on.
    ways: Vec<(Way, Vec<usize>)>,
    /// The first line of what is done on every way out.
    closes: Option<usize>,
    /// Where those who only pass through go on behind that.
    passes: Vec<usize>,
}

/// Goes through the blocks from the outside in.
struct Builder<'a> {
    graph: Graph<'a>,
    around: Vec<Around>,
    /// A closure starts a fresh set of local bindings each time it is called.
    separate_calls: bool,
}

impl<'a> Graph<'a> {
    /// The ways through a function.
    pub fn new(body: &'a Body) -> Self {
        Self::build(body, false)
    }

    /// Paths in one activation. A nested body cannot assign names in its parent.
    pub(crate) fn bindings(body: &'a Body) -> Self {
        Self::build(body, true)
    }

    /// Number the lines and connect each to its possible successors.
    fn build(body: &'a Body, separate_calls: bool) -> Self {
        let mut lines = Vec::new();
        collect(&body.lines, &mut lines);

        let next = vec![Vec::new(); lines.len()];
        let mut builder =
            Builder { graph: Graph { lines, next }, around: Vec::new(), separate_calls };
        builder.block(&body.lines, &[]);
        builder.graph
    }

    /// For each line, those that may come right before it.
    pub fn before(&self) -> Vec<Vec<usize>> {
        let mut before = vec![Vec::new(); self.lines.len()];
        for (from, all) in self.next.iter().enumerate() {
            all.iter().for_each(|to| before[*to].push(from));
        }
        before
    }
}

/// All lines in the order of their numbers.
fn collect<'a>(lines: &'a [Line], all: &mut Vec<&'a Line>) {
    for line in lines {
        debug_assert_eq!(line.number, all.len());
        all.push(line);
        line.step.below().into_iter().for_each(|below| collect(below, all));
    }
}

/// Where a block begins, or what comes behind it where it is empty.
fn first(lines: &[Line], after: &[usize]) -> Vec<usize> {
    lines.first().map_or_else(|| after.to_vec(), |line| vec![line.number])
}

impl<'a> Builder<'a> {
    /// The lines of a block, which goes on at one of `after`.
    fn block(&mut self, lines: &'a [Line], after: &[usize]) {
        for (at, line) in lines.iter().enumerate() {
            let after = first(&lines[at + 1..], after);
            let mut next = self.line(line, &after);
            if let Some(Step::Leave { to, .. }) = line.step.cancelled() {
                next.extend(self.leave(to));
            }
            self.graph.next[line.number] = next;
        }
    }

    /// What may come behind one line.
    fn line(&mut self, line: &'a Line, after: &[usize]) -> Vec<usize> {
        match &line.step {
            Step::Try { failed: other, .. } | Step::Open { no: other, .. } => {
                self.block(other, after);
                [after.to_vec(), first(other, after)].concat()
            }
            Step::Choose { yes, no, .. } => {
                self.block(yes, after);
                self.block(no, after);
                [first(yes, after), first(no, after)].concat()
            }

            Step::Batch { work, .. } => {
                let next = [after, &[line.number]].concat();
                self.block(work, &next);
                [first(work, after), after.to_vec()].concat()
            }
            Step::Together(calls) => {
                self.block(calls, after);
                first(calls, after)
            }

            Step::Leave { to, .. } => self.leave(*to),
            Step::Rust(_) => Vec::new(),
            _ => self.nested(line, after),
        }
    }

    /// What may come behind a line whose block others leave.
    fn nested(&mut self, line: &'a Line, after: &[usize]) -> Vec<usize> {
        match &line.step {
            Step::Loop { way, body } => {
                let again = vec![line.number];
                let ways =
                    vec![(Way::Behind(*way), after.to_vec()), (Way::Again(*way), again.clone())];
                self.inside(ways, None, |builder| builder.block(body, &again));
                first(body, &again)
            }

            Step::Scope { way, body, closes } => {
                let behind = first(closes, after);
                let closing = closes.first().map(|line| line.number);
                let ways = vec![(Way::Behind(*way), behind.clone())];

                let passes = self.inside(ways, closing, |builder| builder.block(body, &behind));
                self.block(closes, &[after, &passes].concat());
                first(body, &behind)
            }

            Step::Catch { number, body, handlers } => {
                let caught: Vec<usize> =
                    handlers.iter().flat_map(|one| first(&one.body, after)).collect();
                let ways = vec![(Way::Failed(Exit::Try(*number)), caught)];

                self.inside(ways, None, |builder| builder.block(body, after));
                handlers.iter().for_each(|one| self.block(&one.body, after));
                first(body, after)
            }

            // A one-shot callback has no edge from the end of its body to the beginning.
            Step::Make { what: Make::Closure { body, once, .. }, .. } => {
                let around = std::mem::take(&mut self.around);
                if self.separate_calls {
                    self.block(body, &[]);
                    self.around = around;
                    return after.to_vec();
                }
                let next = [after.to_vec(), first(body, after)].concat();
                let again = if *once { after.to_vec() } else { next.clone() };
                let ways = [Way::Caller, Way::Failed(Exit::Caller)];
                let ways = ways.into_iter().map(|way| (way, again.clone())).collect();

                self.inside(ways, None, |builder| builder.block(body, &again));
                self.around = around;
                next
            }

            _ => after.to_vec(),
        }
    }

    /// Goes through lines that a block is around. Gives where those go on that pass its end.
    fn inside(
        &mut self,
        ways: Vec<(Way, Vec<usize>)>,
        closes: Option<usize>,
        lines: impl FnOnce(&mut Self),
    ) -> Vec<usize> {
        self.around.push(Around { ways, closes, passes: Vec::new() });
        lines(self);
        self.around.pop().map(|one| one.passes).unwrap_or_default()
    }

    /// Where a line goes that leaves: through the end of each block on the way, and then there.
    fn leave(&mut self, to: Way) -> Vec<usize> {
        if matches!(to, Way::Stop | Way::Never | Way::Ended) {
            return Vec::new();
        }
        let leads = |one: &Around| one.ways.iter().find(|(way, _)| *way == to).cloned();
        let target = self.around.iter().rposition(|one| leads(one).is_some());
        let mut there = target.and_then(|at| leads(&self.around[at])).map_or(Vec::new(), |it| it.1);

        // From the outside in: whoever passes the end of a block goes on at the next one.
        let from = target.map_or(0, |at| at + 1);
        for one in &mut self.around[from..] {
            if let Some(closes) = one.closes {
                one.passes.extend(there);
                there = vec![closes];
            }
        }
        there
    }
}

/// For each line, which of so many things hold right behind it, where `flows` says what a line makes of
/// what holds behind it.
pub fn backwards(
    graph: &Graph,
    count: usize,
    flows: impl Fn(usize, &mut Vec<bool>),
) -> Vec<Vec<bool>> {
    let before = graph.before();
    let mut behind = vec![vec![false; count]; graph.lines.len()];
    let mut open: Vec<usize> = (0..graph.lines.len()).collect();
    let mut waits: HashMap<usize, ()> = open.iter().map(|at| (*at, ())).collect();

    while let Some(at) = open.pop() {
        waits.remove(&at);
        let mut holds = behind[at].clone();
        flows(at, &mut holds);

        for &from in &before[at] {
            let mut is_new = false;
            for (one, holds) in behind[from].iter_mut().zip(&holds) {
                is_new |= *holds && !*one;
                *one |= *holds;
            }

            if is_new && waits.insert(from, ()).is_none() {
                open.push(from);
            }
        }
    }
    behind
}
