//! Variables that get a value in a `try`, and another one behind it.

use crate::check::checker::Checker;
use crate::check::flow::State;
use crate::program::{Each, Exit, ExprKind, Handler, Source, Stmt, StmtKind, VarId};

impl Checker {
    /// Notes the variables without a value at the `start` that the `body` of a `try` may have given one,
    /// when an `except` or the lines behind `finally` give them another.
    pub fn given_twice(
        &mut self,
        start: &State,
        number: usize,
        body: &[Stmt],
        handlers: &[Handler],
        finally: &[Stmt],
    ) {
        for var in &start.unset {
            let is_given = |lines: &[Stmt]| lines.iter().any(|line| gives(line, *var));
            let ways = || handlers.iter().map(|one| one.body.as_slice());

            let is_caught = ways().any(is_given) && fails_then(body, *var, number, &mut false);
            let is_first = is_given(body) || ways().any(is_given);
            if is_caught || is_first && is_given(finally) {
                self.vars[*var].changes = true;
            }
        }
    }
}

/// Whether a line, or one below it, gives a variable a value.
fn gives(line: &Stmt, var: VarId) -> bool {
    let is_it = match &line.kind {
        StmtKind::Set { var: one, .. } => *one == var,
        StmtKind::Unpack { slot, .. } => slot.vars().contains(&var),
        _ => false,
    };
    is_it || line.blocks().into_iter().flatten().any(|line| gives(line, var))
}

/// Whether something can fail for the `try` with this number after a variable was `given` a value.
fn fails_then(lines: &[Stmt], var: VarId, number: usize, given: &mut bool) -> bool {
    for line in lines {
        if *given && fails(line, number) {
            return true;
        }

        // A loop may come to its first line again. The parts of a `try` come one after the other.
        let rounds = match line.kind {
            StmtKind::While { .. } | StmtKind::For { .. } => 2,
            _ => 1,
        };
        let is_in_turn = matches!(line.kind, StmtKind::Try(_));
        let mut after = *given;

        for block in line.blocks().repeat(rounds) {
            let mut here = if rounds == 2 || is_in_turn { after } else { *given };
            if fails_then(block, var, number, &mut here) {
                return true;
            }
            after |= here;
        }

        *given = after || gives(line, var);
    }
    false
}

/// Whether a line itself can fail for the `try` with this number.
fn fails(line: &Stmt, number: usize) -> bool {
    let is_it = |exit: &Exit| *exit == Exit::Try(number);

    match &line.kind {
        StmtKind::Raise { exit, .. } | StmtKind::Again { exit, .. } if is_it(exit) => return true,
        StmtKind::For { each, .. } if ends_there(each, number) => return true,
        _ => {}
    }

    let mut found = false;
    for value in line.values() {
        value.walk(&mut |one| {
            found |= match &one.kind {
                ExprKind::Handled { exit, .. } | ExprKind::Leave(_, exit) => is_it(exit),
                ExprKind::Comprehension(one) | ExprKind::SetComprehension(one) => {
                    ends_there(&one.each, number)
                }

                ExprKind::DictComprehension(one) => ends_there(&one.each, number),
                ExprKind::Test(one) => ends_there(&one.each, number),
                _ => false,
            }
        });
    }
    found
}

/// Whether an item that cannot be had is an error for the `try` with this number.
fn ends_there(each: &Each, number: usize) -> bool {
    /// The same for what it goes through.
    fn ends(source: &Source, number: usize) -> bool {
        match source {
            Source::Rust { fails: Some(one), .. } | Source::Iter { fails: Some(one), .. } => {
                one.exit == Exit::Try(number)
            }
            Source::Enumerate { of, .. } => ends(of, number),
            Source::Zip(all, _) => all.iter().any(|one| ends(one, number)),
            _ => false,
        }
    }
    each.levels().any(|level| ends(&level.source, number))
}
