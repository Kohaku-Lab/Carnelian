//! `-a**2` as `-(a**2)`, which nobody misreads.

use crate::syntax::layout::pieces::{Kind, Leaf};

/// Puts brackets around each power that a `-` stands before.
pub fn with_brackets(leaves: &mut Vec<Leaf>) {
    let mut at = 0;
    while at < leaves.len() {
        let is_sign = matches!(leaves[at].text.as_str(), "-" | "+" | "~")
            && !(at > 0 && leaves[at - 1].ends_value());
        if let Some(end) = power(leaves, at + 1).filter(|_| is_sign) {
            let next = leaves.iter().map(|leaf| leaf.id).max().unwrap_or(0) + 1;
            leaves.insert(end, Leaf::new(next + 1, Kind::Close, ")"));
            leaves.insert(at + 1, Leaf::new(next, Kind::Open, "("));
        }
        at += 1;
    }
}

/// The place behind the power that begins here, if it is one.
fn power(leaves: &[Leaf], start: usize) -> Option<usize> {
    let base = match leaves.get(start)?.kind {
        Kind::Open => closed(leaves, start)?,
        _ => start + 1,
    };
    if !leaves[start].begins_value() || !leaves.get(base)?.is("**") {
        return None;
    }
    exponent(leaves, base + 1)
}

/// The place behind what stands on the right of a `**`.
fn exponent(leaves: &[Leaf], start: usize) -> Option<usize> {
    let signs = leaves[start..]
        .iter()
        .take_while(|leaf| matches!(leaf.text.as_str(), "-" | "+" | "~"))
        .count();
    let end = part(leaves, start + signs)?;
    match leaves.get(end).is_some_and(|leaf| leaf.is("**")) {
        true => exponent(leaves, end + 1),
        false => Some(end),
    }
}

/// The place behind a name, a number or something between brackets, with the calls that follow.
fn part(leaves: &[Leaf], start: usize) -> Option<usize> {
    let mut at = match leaves.get(start)?.kind {
        Kind::Open => closed(leaves, start)?,
        _ if leaves[start].ends_value() => start + 1,
        _ => return None,
    };
    loop {
        match leaves.get(at) {
            Some(leaf) if leaf.is(".") => at += 2,
            Some(leaf) if leaf.is("(") || leaf.is("[") => at = closed(leaves, at)?,
            _ => return Some(at),
        }
    }
}

/// The place behind the bracket that closes the one here.
fn closed(leaves: &[Leaf], open: usize) -> Option<usize> {
    let mut deep = 0;
    let end = leaves[open..].iter().position(|leaf| {
        match leaf.kind {
            Kind::Open => deep += 1,
            Kind::Close => deep -= 1,
            _ => {}
        }
        deep == 0
    });
    end.map(|end| open + end + 1)
}
