//! Where each variable is used, and where for the last time.

use std::collections::{HashMap, HashSet};

use crate::program::{Closure, Exit, Expr, ExprKind, Function, Stmt, StmtKind, VarId};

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

    /// The latest use of each variable so far, unless it may come again.
    latest: HashMap<VarId, Option<usize>>,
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

        uses.last.extend(uses.latest.values().copied().flatten());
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
            }

            if is_while {
                self.line(line);
            }

            // What names look into is not given away.
            let held = self.held.len();
            if let StmtKind::Match { subject, .. } = &line.kind {
                self.held.extend(subject.root());
            }

            // What stands behind `finally` still comes after a line that leaves.
            let has_finally = matches!(&line.kind, StmtKind::Try(one) if !one.finally.is_empty());
            self.at_last += usize::from(has_finally);
            line.blocks().into_iter().for_each(|block| self.block(block));
            self.at_last -= usize::from(has_finally);
            self.held.truncate(held);
            if is_loop {
                self.loops.pop();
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

        for (var, at, is_again) in &found {
            let is_alone = found.iter().filter(|(other, ..)| other == var).count() == 1;
            if !is_alone || *is_again || self.held.contains(var) {
                continue;
            }

            let is_free = |one: &&Stmt| {
                !may_leave(one) && !one.values().iter().any(|value| value.vars().contains(var))
            };
            let is_new =
                |one: &Stmt| matches!(one.kind, StmtKind::Set { var: new, .. } if new == *var);
            if next.iter().take_while(is_free).any(is_new) {
                self.last.insert(*at);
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

        for (var, at, is_again) in &found {
            let is_alone = found.iter().filter(|(other, ..)| other == var).count() == 1;
            let is_home = match self.homes.get(var) {
                Some(home) => *home == self.loops,
                None => self.loops.is_empty(),
            };

            // What leaves the function comes last on its way, whatever stands below.
            let is_held = self.held.contains(var);
            let is_free = is_alone && !is_again && !is_held && (is_home || leaves);
            if leaves && is_free {
                self.last.insert(*at);
                self.latest.insert(*var, Some(*at));
            } else {
                self.latest.insert(*var, is_free.then_some(*at));
            }
        }
    }
}

/// Whether something may leave a line before its end, or whether it has more lines in it.
fn may_leave(line: &Stmt) -> bool {
    let is_plain = matches!(
        line.kind,
        StmtKind::Set { .. } | StmtKind::Put { .. } | StmtKind::Value(_) | StmtKind::Unpack { .. }
    );

    let mut leaves = !is_plain;
    for value in line.values() {
        value.walk(&mut |one| {
            leaves |= matches!(
                one.kind,
                ExprKind::Handled { .. } | ExprKind::Leave(..) | ExprKind::Closure(_)
            );
        });
    }
    leaves
}

/// Collects the variables in a value, each with its place and whether it may be used there again.
fn collect(value: &Expr, is_again: bool, found: &mut Vec<(VarId, usize, bool)>) {
    if let ExprKind::Local(var) = value.kind {
        found.push((var, place(value), is_again));
        return;
    }

    let runs_often = matches!(
        value.kind,
        ExprKind::Comprehension(_)
            | ExprKind::SetComprehension(_)
            | ExprKind::DictComprehension(_)
            | ExprKind::Test(_)
            | ExprKind::Sort(_)
            | ExprKind::Sorted(_)
            | ExprKind::Handled { .. }
    );

    for child in value.children() {
        // The call before `or raise` runs once, and the error behind it in a function of its own.
        let is_call =
            matches!(&value.kind, ExprKind::Handled { call, .. } if std::ptr::eq(&**call, child));
        collect(child, is_again || runs_often && !is_call, found);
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
