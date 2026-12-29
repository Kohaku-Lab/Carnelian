//! Splitting a line at its last brackets.

use std::collections::HashSet;

use crate::syntax::layout::pieces::{Kind, Leaf, Line, WIDTH};
use crate::syntax::layout::splitting::fitting::Parts;
use crate::syntax::layout::splitting::omitting::{can_omit, is_better};
use crate::syntax::layout::splitting::trailers::Trailers;

/// Splits a line at the last brackets after which its first part is short. Those behind them stay together.
pub fn at_brackets(line: &Line, is_forced: bool) -> Option<Vec<Line>> {
    let mut line = line.clone();
    let mut trailers = Trailers::of(&line);
    let mut first = None;

    while let Some(omitted) = trailers.next(&line) {
        if is_hopeless(&line, &omitted) {
            continue;
        }
        let lines = at_last(&line, is_forced, &omitted)?;
        let is_wide_by_note = || lines[0].width_without_notes().is_some_and(|width| width <= WIDTH);
        if lines[0].is_short() || !omitted.is_empty() && is_wide_by_note() {
            return Some(lines);
        }

        // Brackets that were tried are there from now on.
        line.write_as(&lines);
        if first.is_none() && omitted.is_empty() {
            first = Some(lines);
        }
    }
    first.or_else(|| at_last(&line, is_forced, &HashSet::new()))
}

/// Whether the line up to the last brackets that are not omitted is too long anyway.
fn is_hopeless(line: &Line, omitted: &HashSet<usize>) -> bool {
    let is_end = |leaf: &&Leaf| leaf.kind == Kind::Close && !omitted.contains(&leaf.id);
    let Some(partner) = line.leaves.iter().rev().find(is_end).map(|leaf| leaf.partner) else {
        return false;
    };
    let Some(open) = line.leaves.iter().position(|leaf| leaf.id == partner) else {
        return false;
    };

    let length = |leaf: &Leaf| usize::from(leaf.has_space) + leaf.text.chars().count();
    let before: usize = line.leaves[..open].iter().map(length).sum();
    !omitted.is_empty() && !line.leaves[open].text.is_empty() && 4 * line.depth + before > WIDTH
}

/// Splits at the last brackets that are not omitted. Those that are not written are taken only when nothing else
/// reads better.
fn at_last(line: &Line, is_forced: bool, omitted: &HashSet<usize>) -> Option<Vec<Line>> {
    let parts = Parts::at_last(line, omitted)?;
    if is_forced || !parts.is_optional() || !can_omit(&parts) {
        return Some(parts.written());
    }

    let mut more = omitted.clone();
    more.insert(parts.tail.leaves[0].id);
    if let Some(without) = Parts::at_last(line, &more) {
        if !is_better(&without, &parts) {
            return Some(parts.written());
        }
        if let Some(lines) = at_last_again(line, without, &more) {
            return Some(lines);
        }
    }

    // Brackets around something that stays too long would say nothing.
    let has_text = parts.head.has_long_text() || parts.tail.has_long_text();
    let is_stuck = !can_be_split(&parts.body) && !parts.body.is_short();
    let is_chain = line.leaves.iter().filter(|leaf| leaf.is("=")).count() > 1;
    let is_case = line.begins_with("case") && !has_text;
    (is_chain || is_case || !is_stuck && !has_text).then(|| parts.written())
}

/// Goes on with the parts that were found without brackets which are not written.
fn at_last_again(line: &Line, parts: Parts, omitted: &HashSet<usize>) -> Option<Vec<Line>> {
    match parts.is_optional() {
        true => at_last(line, false, omitted),
        false => Some(parts.written()),
    }
}

/// Whether a line has a place where it can be split at all.
fn can_be_split(line: &Line) -> bool {
    let leaves = &line.leaves;
    if leaves.len() < 2 {
        return false;
    }
    if leaves[0].kind != Kind::Text || !leaves[1].is(".") {
        return true;
    }

    // `"...".join(names)` is one thing.
    let calls = leaves.iter().filter(|leaf| leaf.kind == Kind::Open).count();
    let dots = leaves.iter().filter(|leaf| leaf.is(".")).count();
    let is_plain = |at: usize| match leaves[at].kind {
        Kind::Open => leaves[at + 1].kind == Kind::Close,
        Kind::Name => leaves[at + 1].is(".") || leaves[at + 1].kind == Kind::Open,
        Kind::Close => true,
        _ => leaves[at].is(".") || at == 0,
    };
    (0..leaves.len() - 1).all(is_plain) && !(dots > 1 && calls > 1)
}
