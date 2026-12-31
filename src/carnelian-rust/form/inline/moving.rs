//! Which values go to where they are used.

use std::collections::HashSet;

use crate::form::inline::fitting::{fits, plain_text};
use crate::form::inline::places::{takes, Takes};
use crate::form::inline::putting::put;
use crate::form::inline::values::does::{does_when, is_function, may_stop_when, Does, When};
use crate::form::inline::values::finding::finds;
use crate::form::inline::values::said::said_once;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Stmt, StmtKind};

/// How values move.
pub struct Moves<'a> {
    /// The names that are said once.
    pub once: HashSet<String>,
    pub plain: &'a Plain<'a>,
    pub when: When,
}

/// Puts values where they are used, in the lines of a function. `temporary` are the names that no program says.
pub fn inline(lines: &mut Vec<Stmt>, temporary: &HashSet<String>, plain: &Plain, when: When) {
    let moves = Moves { once: said_once(lines, temporary), plain, when };
    block(lines, &moves);
}

/// The lines of one block, from the last to the first, so that what is put into a line can go on with it.
fn block(lines: &mut Vec<Stmt>, how: &Moves) {
    for line in lines.iter_mut() {
        line.kind.blocks_mut().into_iter().for_each(|below| block(below, how));
        line.kind.values_mut().into_iter().for_each(|value| inside(value, how));
    }

    let mut at = lines.len();
    while at > 0 {
        at = at.min(lines.len()) - 1;
        if how.when == When::Late {
            chosen(lines, at, &how.once);
        }
        moves(lines, at, how);
    }
}

/// Puts the value of a line where its name is used, and says whether it went. What stands before it and is only
/// used here comes along.
fn moves(lines: &mut Vec<Stmt>, mut at: usize, how: &Moves) -> bool {
    let does = |value: &Expr| does_when(value, how.when);
    if !is_free(&lines[at], how) {
        return false;
    }
    while how.when == When::Late && at > 0 && brings(&lines[at - 1], &lines[at]) {
        let count = lines.len();
        let went = moves(lines, at - 1, how);
        at -= count - lines.len();
        if !went {
            break;
        }
    }

    let StmtKind::Let { name, value: Some(value), .. } = &lines[at].kind else { return false };
    // What does nothing can wait for as long as it wants.
    let user = match does(value) {
        Does::Nothing => (at + 1..lines.len()).find(|line| finds(&lines[*line].kind, name)),
        _ => Some(at + 1).filter(|line| *line < lines.len()),
    };
    let shows = |one: &Expr| match how.when {
        When::Early => None,
        When::Late => plain_text(one, &lines[..at]),
    };
    let fits = |user: &usize| fits(&lines[*user].kind, (name, value), &shows, how);
    let Some(user) = user.filter(fits) else { return false };

    if !how.plain.places.same_line(lines[at].span, lines[user].span)
        && (does(value) == Does::Acts || may_stop_when(value, how.when))
    {
        return false;
    }

    let taken = lines.remove(at);
    if let StmtKind::Let { name, value: Some(value), .. } = taken.kind {
        let borrowed = matches!(&value, Expr::Borrow(of) if matches!(**of, Expr::Name(_)));
        let auto = borrowed && how.plain.auto_borrow.contains(&name);
        let value = if auto { value.receiver() } else { value };
        put(&mut lines[user - 1].kind, &name, value, how.plain.program);
    }
    true
}

/// Whether a line only gives a name to a value that is used once.
fn is_free(line: &Stmt, how: &Moves) -> bool {
    let StmtKind::Let { mutable: false, name, value: Some(value), ty } = &line.kind else {
        return false;
    };
    // One of several classes becomes `dyn` only by the type that is said here.
    let is_open = ty.as_ref().is_some_and(|ty| ty.contains("dyn "));
    how.once.contains(name) && (!is_open || (how.when == When::Late && says_open(value, how)))
}

/// Whether a value is `dyn` by itself, or a function, which becomes that where the line says so.
fn says_open(value: &Expr, how: &Moves) -> bool {
    match value {
        Expr::As { .. } => true,
        Expr::Items(all) => all.iter().all(|one| says_open(one, how)),
        Expr::Call { function, .. } if !function.contains("::") => {
            takes(how.plain.program, function) == Takes::Known
        }
        _ => is_function(value),
    }
}

/// Whether a line only looks at something, for another line that uses it.
fn brings(line: &Stmt, to: &Stmt) -> bool {
    let StmtKind::Let { name, value: Some(value), .. } = &line.kind else { return false };
    does_when(value, When::Late) <= Does::Looks && finds(&to.kind, name)
}

/// Lets a `match` give its value the name that the next line has for it.
fn chosen(lines: &mut Vec<Stmt>, at: usize, once: &HashSet<String>) {
    let Some([Stmt { kind: StmtKind::Match { takes: Some(takes), .. }, .. }, next]) =
        lines.get_mut(at..at + 2)
    else {
        return;
    };
    let StmtKind::Let { mutable, name, ty, value: Some(Expr::Name(from)) } = &next.kind else {
        return;
    };

    let is_turned = ty.as_ref().is_some_and(|ty| ty.contains("dyn "));
    if !is_turned && once.contains(from) && *takes == format!("let {from} = ") {
        let ty = ty.as_ref().map(|ty| format!(": {ty}")).unwrap_or_default();
        *takes = format!("let {}{name}{ty} = ", if *mutable { "mut " } else { "" });
        lines.remove(at + 1);
    }
}

/// The blocks that stand in a value.
fn inside(value: &mut Expr, how: &Moves) {
    value.change_lines(|lines| block(lines, how));
    value.all_parts_mut().into_iter().for_each(|part| inside(part, how));
}
