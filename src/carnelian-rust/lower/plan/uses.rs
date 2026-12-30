//! Where each variable is used, and where for the last time.

use std::collections::{HashMap, HashSet};

use crate::lower::plan::last::{collect, may_leave, merge_branches, safe_last_in_line};
use crate::program::{Closure, Exit, Expr, ExprKind, Function, Stmt, StmtKind, VarId};

/// The latest movable addresses of each variable so far (`None` when a use cannot move).
pub type Latest = HashMap<VarId, Option<Vec<usize>>>;

/// The uses of the variables of a function.
#[derive(Default)]
pub struct Uses {
    /// How often each variable gets a value.
    pub assigned: HashMap<VarId, usize>,
    /// The variables of lists that something is made from.
    pub sources: HashSet<VarId>,
    /// Whether the function has a `rust:` block whose variable uses are not tracked.
    pub has_rust: bool,
    /// The uses after which nothing needs the variable, by where they are in memory.
    last: HashSet<usize>,

    /// The latest uses of each variable so far, unless it may come again.
    latest: Latest,
    /// The loops around each variable where it got its first value.
    homes: HashMap<VarId, Vec<usize>>,
    /// The variables that the names of a `match` around are parts of.
    held: Vec<VarId>,
    /// How many `finally` are around the line at hand.
    at_last: usize,
    /// The loops around the line at hand.
    loops: Vec<usize>,
    count: usize,
}

/// Where a value is in memory. The program stays where it is while it is lowered.
pub fn place(value: &Expr) -> usize {
    std::ptr::from_ref(value) as usize
}

impl Uses {
    /// Goes through a function.
    pub fn new(function: &Function) -> Self {
        let mut uses = Uses::default();
        uses.block(&function.body);

        uses.last.extend(uses.latest.values().flatten().flatten().copied());
        uses
    }

    /// Whether nothing needs the variable `value` after this.
    pub fn is_last(&self, value: &Expr) -> bool {
        self.last.contains(&place(value))
    }

    /// Whether something looks at a variable.
    pub fn is_used(&self, var: VarId) -> bool {
        self.latest.contains_key(&var)
    }

    /// Goes through the lines of a block.
    fn block(&mut self, lines: &[Stmt]) {
        for (at, line) in lines.iter().enumerate() {
            if matches!(line.kind, StmtKind::Rust(_)) {
                self.has_rust = true;
            }
            self.gives(line);

            let is_loop = matches!(line.kind, StmtKind::While { .. } | StmtKind::For { .. });
            let is_while = matches!(line.kind, StmtKind::While { .. });
            if !is_while {
                self.line(line);
            }
            self.renewed(line, &lines[at + 1..]);

            if is_loop {
                self.count += 1;
                self.loops.push(self.count);
                if let StmtKind::For { each, .. } = &line.kind {
                    for var in &each.items {
                        self.homes.insert(*var, self.loops.clone());
                    }
                }
            }
            if is_while {
                self.line(line);
            }

            self.sub_blocks(line);
            if is_loop {
                self.loops.pop();
            }
        }
    }

    /// Walks the child blocks of `line`, branching `latest` across mutually exclusive arms.
    fn sub_blocks(&mut self, line: &Stmt) {
        match &line.kind {
            StmtKind::If { body, otherwise, .. } => {
                let before = self.latest.clone();
                self.block(body);
                let yes = std::mem::replace(&mut self.latest, before.clone());
                self.block(otherwise);
                let no = std::mem::take(&mut self.latest);
                self.latest = merge_branches(&before, &[yes, no]);
            }

            StmtKind::Match { subject, arms } => {
                let before = self.latest.clone();
                let mut after = Vec::with_capacity(arms.len());
                for arm in arms {
                    self.latest = before.clone();
                    let held = self.held.len();
                    if !arm.case.vars().is_empty() {
                        self.held.extend(subject.root());
                    }

                    self.block(&arm.body);
                    self.held.truncate(held);
                    after.push(std::mem::take(&mut self.latest));
                }
                self.latest = merge_branches(&before, &after);
            }

            _ => {
                let has_finally =
                    matches!(&line.kind, StmtKind::Try(one) if !one.finally.is_empty());
                self.at_last += usize::from(has_finally);
                line.blocks().into_iter().for_each(|block| self.block(block));
                self.at_last -= usize::from(has_finally);
            }
        }
    }

    /// Notes the variables in a line that get another value in one of the `next` lines, before anything
    /// looks at them again. The line can have the old one.
    fn renewed(&mut self, line: &Stmt, next: &[Stmt]) {
        if may_leave(line) {
            return;
        }
        let mut found = Vec::new();
        line.values().into_iter().for_each(|value| collect(value, false, &mut found));

        let mut checked = HashSet::new();
        for (var, _, _) in &found {
            if !checked.insert(*var) || self.held.contains(var) {
                continue;
            }

            let is_free = |one: &&Stmt| {
                !may_leave(one) && !one.values().iter().any(|value| value.vars().contains(var))
            };
            let is_new =
                |one: &Stmt| matches!(one.kind, StmtKind::Set { var: new, .. } if new == *var);
            if !next.iter().take_while(is_free).any(is_new) {
                continue;
            }

            let safe = safe_last_in_line(line, *var);
            for (v, at, is_again) in &found {
                if v == var && !*is_again && safe.contains(at) {
                    self.last.insert(*at);
                }
            }
        }
    }

    /// Goes through a function that is a value, as through a loop that nothing leaves.
    fn closure(&mut self, one: &Closure) {
        self.count += 1;
        self.loops.push(self.count);
        self.at_last += 1;
        self.block(&one.body);
        if let Some(value) = &one.value {
            let mut found = Vec::new();
            collect(value, true, &mut found);
            found.into_iter().for_each(|(var, ..)| {
                self.latest.insert(var, None);
            });
        }

        self.at_last -= 1;
        self.loops.pop();
    }

    /// Notes the variables that a line gives a value.
    fn gives(&mut self, line: &Stmt) {
        match &line.kind {
            StmtKind::Declare(var) => {
                self.homes.insert(*var, self.loops.clone());
            }

            StmtKind::Unpack { slot, .. } => {
                for var in slot.vars() {
                    *self.assigned.entry(var).or_default() += 1;
                    self.homes.insert(var, self.loops.clone());
                }
            }

            StmtKind::Set { var, is_first, .. } => {
                *self.assigned.entry(*var).or_default() += 1;
                if *is_first {
                    self.homes.insert(*var, self.loops.clone());
                }
            }
            _ => {}
        }
    }

    /// Notes the uses in one line.
    fn line(&mut self, line: &Stmt) {
        let leaves = match line.kind {
            StmtKind::Return(_) | StmtKind::Raise { exit: Exit::Caller, .. } => self.at_last == 0,
            _ => false,
        };

        // A function in this one may run at any time, and as often as somebody likes.
        for value in line.values() {
            let mut inner: Vec<&Closure> = Vec::new();
            value.walk(&mut |one| {
                if let ExprKind::Closure(one) = &one.kind {
                    inner.push(one);
                }
            });
            inner.into_iter().for_each(|one| self.closure(one));
        }

        let mut found: Vec<(VarId, usize, bool)> = Vec::new();
        for value in line.values() {
            collect(value, false, &mut found);
            value.walk(&mut |one| {
                if let ExprKind::Comprehension(made) | ExprKind::SetComprehension(made) = &one.kind
                {
                    let sources = made.each.levels().flat_map(|level| level.source.values());
                    self.sources.extend(sources.filter_map(Expr::root));
                }
            });
        }

        self.record_line_uses(line, &found, leaves);
    }

    /// Updates `latest` and `last` for every variable appearing in `found`.
    fn record_line_uses(&mut self, line: &Stmt, found: &[(VarId, usize, bool)], leaves: bool) {
        let mut seen = HashSet::new();
        for (var, _, _) in found {
            if !seen.insert(*var) {
                continue;
            }

            let is_home = match self.homes.get(var) {
                Some(home) => *home == self.loops,
                None => self.loops.is_empty(),
            };
            let is_held = self.held.contains(var);
            if is_held || !(is_home || leaves) {
                self.latest.insert(*var, None);
                continue;
            }

            let safe = safe_last_in_line(line, *var);
            let movable: Vec<usize> = found
                .iter()
                .filter(|(v, at, is_again)| v == var && !*is_again && safe.contains(at))
                .map(|(_, at, _)| *at)
                .collect();

            if leaves && !movable.is_empty() {
                self.last.extend(movable.iter().copied());
                self.latest.insert(*var, Some(movable));
            } else {
                self.latest.insert(*var, (!movable.is_empty()).then_some(movable));
            }
        }
    }
}

/// Calls `see` with every value in these lines and in the blocks below them.
pub fn every_value<'a>(lines: &'a [Stmt], see: &mut impl FnMut(&'a Expr)) {
    for line in lines {
        for value in line.values() {
            see(value);
            let mut inner: Vec<&'a Closure> = Vec::new();
            value.walk(&mut |one| {
                if let ExprKind::Closure(one) = &one.kind {
                    inner.push(one);
                }
            });

            for one in inner {
                every_value(&one.body, see);
                one.value.iter().for_each(&mut *see);
            }
        }

        line.blocks().into_iter().for_each(|block| every_value(block, see));
    }
}
