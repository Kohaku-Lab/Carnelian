//! A long line as several ones. The way to split is that of Black (see `LICENSE-BLACK` beside this).

mod brackets;
mod delimiters;
mod fitting;
mod omitting;
mod signature;
mod trailers;

use crate::syntax::layout::pieces::{Kind, Line, WIDTH};
use crate::syntax::layout::splitting::brackets::at_brackets;
use crate::syntax::layout::splitting::delimiters::{at_comments, at_delimiters};
use crate::syntax::layout::splitting::signature::at_parameters;

/// A way to split a line, or nothing when the line has no place for it. With `true` the brackets that are not
/// written are always taken.
type Way = fn(&Line, bool) -> Option<Vec<Line>>;

/// The lines that a line becomes.
pub fn split(line: Line) -> Vec<Line> {
    split_so(line, false)
}

/// The same, where `is_forced` says that brackets which are not written are taken.
fn split_so(line: Line, is_forced: bool) -> Vec<Line> {
    // The names behind an `export` have no brackets around them.
    let is_whole = line.begins_with("export") && !line.is_inside;
    let is_apart = line.is_inside && line.has_comment();
    if is_whole || !line.must_split && !line.is_spread() && line.is_short() && !is_apart {
        return vec![line];
    }

    let ways: &[Way] = match line.is_inside {
        _ if (line.begins_with("def") || line.begins_with("async")) && !gives_spread(&line) => {
            &[at_parameters]
        }
        true => &[at_delimiters, at_comments, at_brackets],
        false => &[at_brackets],
    };
    for way in ways {
        if let Some(lines) = tried(&line, *way, is_forced) {
            return lines;
        }
    }

    // A comment cannot stand in a line with something behind it.
    match line.has_comment() {
        true => at_comments(&line, is_forced).unwrap_or(vec![line]),
        false => vec![line],
    }
}

/// Whether a comma asks for lines in the type that a function gives.
fn gives_spread(line: &Line) -> bool {
    let gives = line.leaves.iter().position(|leaf| leaf.is("->"));
    gives.is_some_and(|at| {
        Line { leaves: line.leaves[at + 1..].to_vec(), ..Line::default() }.is_spread()
    })
}

/// Splits a line in one way, and each part again.
fn tried(line: &Line, way: Way, is_forced: bool) -> Option<Vec<Line>> {
    let parts = way(line, is_forced)?;
    let written = line.text();
    if parts.iter().any(|part| part.text() == written) {
        return None;
    }
    let lines: Vec<Line> = parts.into_iter().flat_map(|part| split_so(part, is_forced)).collect();

    // When the first line is still too long, brackets that are not written may do better.
    let optional = unwritten(line);
    let is_taken = |id: &usize| {
        let all = lines.iter().flat_map(|line| &line.leaves);
        all.into_iter().any(|leaf| leaf.id == *id && !leaf.text.is_empty())
    };

    let has_unwritten = !line.is_tail && line.leaves.iter().any(|leaf| leaf.text.is_empty());
    let is_good = is_forced
        || way as usize != at_brackets as Way as usize
        || !has_unwritten
        || lines[0].width_without_notes().is_some_and(|width| width <= WIDTH)
        || optional.iter().any(is_taken)
        || line.has_long_text()
        || lines[0].is_short();
    if is_good {
        return Some(lines);
    }

    let mut again = line.clone();
    again.write_as(&lines);
    match tried(&again, way, true) {
        Some(second) if second.iter().all(Line::is_short) => Some(second),
        _ => Some(lines),
    }
}

/// The outermost brackets of a line that are not written.
fn unwritten(line: &Line) -> Vec<usize> {
    let mut deep = 0_isize;
    let mut found = Vec::new();
    for leaf in &line.leaves {
        if leaf.kind == Kind::Close {
            deep -= 1;
        }

        if deep == 0 && leaf.text.is_empty() {
            found.push(leaf.id);
        }
        if leaf.kind == Kind::Open {
            deep += 1;
        }
    }
    found
}
