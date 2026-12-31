//! `total += more` for `total = total + more`.

use crate::form::inline::{does, Does};
use crate::form::questions::Known;
use crate::form::rust::{Expr, Sign, Stmt, StmtKind};
use crate::form::tidy::going::times;
use crate::syntax::tree::Op;

/// Writes a line like this, and one that has a name for the place only for that with the place itself.
pub fn adding(lines: &mut Vec<Stmt>, known: &Known) {
    lines.iter_mut().for_each(|line| in_place(&mut line.kind, known));
    (1..lines.len()).rev().for_each(|at| without_name(lines, at));

    // One line needs no braces.
    for line in lines {
        let StmtKind::Value(Expr::Block { body, value, .. }) = &mut line.kind else { continue };
        if matches!(**value, Expr::Unit) && matches!(&body[..], [one] if is_compute(&one.kind)) {
            line.kind = body.remove(0).kind;
        }
    }
}

/// Whether a line is written with such a sign.
fn is_compute(line: &StmtKind) -> bool {
    matches!(line, StmtKind::Compute { .. })
}

/// One line. A type of a crate may only have the sign without `=`.
fn in_place(line: &mut StmtKind, known: &Known) {
    let StmtKind::Assign { place, value } = &*line else { return };
    let Expr::Written(parts) = value else { return };
    let [Err(left), Ok(sign), Err(more)] = parts.as_slice() else { return };

    let op = match sign.as_str() {
        " + " => Op::Add,
        " - " => Op::Subtract,
        " * " => Op::Multiply,
        _ => return,
    };
    // What more there is comes first then, so it cannot change the place.
    let is_free = does(more) != Does::Acts || root(place).is_some_and(|name| !said(more, name));
    if known.has_plain_signs && is_free && left.is_the_place(place) {
        let (place, value) = (place.clone(), more.clone());
        *line = StmtKind::Compute { place, sign: Sign::Op(op), value };
    }
}

/// The variable that a place is in.
fn root(place: &Expr) -> Option<&str> {
    match place {
        Expr::Name(name) => Some(name),
        Expr::Deref(of) | Expr::Field { of, .. } => root(of),
        _ => None,
    }
}

/// Whether a value says a name.
fn said(value: &Expr, name: &str) -> bool {
    let line = StmtKind::Value(value.clone());
    times(&[Stmt { kind: line, span: Default::default() }], name) > 0
}

/// `one.borrow_mut().total += more;` for `let total = &mut one.borrow_mut().total; *total += more;`.
fn without_name(lines: &mut Vec<Stmt>, at: usize) {
    let StmtKind::Let { mutable: false, name, value: Some(Expr::BorrowMut(place)), .. } =
        &lines[at - 1].kind
    else {
        return;
    };
    let StmtKind::Compute { place: Expr::Deref(of), value: more, .. } = &lines[at].kind else {
        return;
    };

    let is_it = matches!(&**of, Expr::Name(of) if of == name);
    let is_ready = matches!(more, Expr::Name(_) | Expr::Int(_) | Expr::Float(_));
    if !is_it || !is_ready || times(&lines[at..], name) != 1 {
        return;
    }

    let there = (**place).clone();
    if let StmtKind::Compute { place, .. } = &mut lines[at].kind {
        *place = there;
    }
    lines.remove(at - 1);
}
