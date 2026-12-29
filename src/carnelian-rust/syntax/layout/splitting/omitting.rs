//! Whether a line reads better without brackets that are only there for the split.

use crate::syntax::layout::pieces::{Kind, Line, DOT, WIDTH};
use crate::syntax::layout::splitting::fitting::Parts;

/// Whether what stands between such brackets can be split without them.
pub fn can_omit(parts: &Parts) -> bool {
    let line = &parts.body;
    let has_note = parts.head.leaves.last().is_some_and(|open| !open.notes.is_empty());
    if has_note || has_bare_comment(line) {
        return false;
    }

    let breaks = line.breaks();
    let most = breaks.iter().copied().max().unwrap_or(0);
    match breaks.iter().filter(|well| **well == most).count() {
        _ if most == 0 => return true,
        1 => {}
        // Several of a kind read better below each other.
        _ => return false,
    }
    if most == DOT {
        return true;
    }

    // One operator between two things, of which the first or the last can be split.
    let leaves = &line.leaves;
    let (first, last) = (&leaves[0], &leaves[leaves.len() - 1]);
    let is_first = first.kind == Kind::Open && leaves[1].kind != Kind::Close;
    if is_first && fits_behind(line) {
        return true;
    }

    let is_last = last.kind == Kind::Close && (last.text != "]" || !last.is_trailer);
    if !is_last || leaves[leaves.len() - 2].kind == Kind::Open {
        return false;
    }
    first.text.contains('\n') || fits_before(line)
}

/// Whether a comment with a line for itself stands outside of all brackets.
fn has_bare_comment(line: &Line) -> bool {
    let closed =
        line.leaves.iter().rposition(|leaf| leaf.kind == Kind::Close && !leaf.text.is_empty());
    let behind = closed.map_or(0, |at| at + 1);
    line.leaves[behind..].iter().any(|leaf| leaf.kind == Kind::Comment)
}

/// Whether everything behind the first brackets fits into the line that closes them.
fn fits_behind(line: &Line) -> bool {
    let partner = line.leaves[0].partner;
    let mut length = 4 * line.depth;
    let mut is_behind = false;

    for (_, leaf, own) in line.lengths() {
        if leaf.text.contains('\n') {
            return false;
        }

        is_behind |= leaf.id == partner;
        if is_behind {
            length += own;
            if length > WIDTH {
                return false;
            }
            if leaf.kind == Kind::Open {
                is_behind = false;
            }
        }
    }
    true
}

/// Whether everything up to the last brackets fits into one line, or can be split itself.
fn fits_before(line: &Line) -> bool {
    let partner = line.leaves[line.leaves.len() - 1].partner;
    let mut length = 4 * line.depth;
    let mut has_others = false;

    for (_, leaf, own) in line.lengths() {
        if leaf.text.contains('\n') {
            return false;
        }
        length += own;
        if leaf.id == partner {
            return has_others || length <= WIDTH;
        }
        has_others |= leaf.kind == Kind::Open;
    }
    false
}

/// Whether the parts `without` such brackets read better than those with them.
pub fn is_better(without: &Parts, with: &Parts) -> bool {
    let head = &with.head.leaves;
    let is_given = head.len() >= 2 && head[head.len() - 2].is("=");
    if !is_given {
        return true;
    }

    // What gets the value has no brackets, or has to be split itself.
    let has_brackets =
        |line: &Line| line.leaves.iter().any(|leaf| matches!(leaf.kind, Kind::Open | Kind::Close));
    let target = Line { leaves: head[..head.len() - 1].to_vec(), ..Line::default() };
    if !has_brackets(&target) || !with.head.is_short_for(WIDTH - 1) || with.head.is_spread() {
        return true;
    }

    let gives = |line: &Line| line.leaves.iter().filter(|leaf| leaf.is("=")).count();
    if gives(&with.head) > 1 && gives(&with.head) > gives(&without.head) {
        return false;
    }

    let leaves = without.head.leaves.iter().rev();
    let has_closed = leaves.take_while(|leaf| !leaf.is("=")).any(|leaf| leaf.kind == Kind::Close);
    has_closed || gives(&without.head) > 0 && without.head.is_short()
}
