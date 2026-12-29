//! A line in three: up to a bracket, what is in it, and the rest.

use std::collections::HashSet;

use crate::syntax::layout::pieces::{Kind, Leaf, Line, COMMA};
use crate::syntax::layout::splitting::delimiters::comma;

/// The three parts of a line.
#[derive(Clone)]
pub struct Parts {
    /// It ends with the bracket.
    pub head: Line,
    pub body: Line,
    /// It begins with the other one.
    pub tail: Line,
}

impl Parts {
    /// The parts around the last pair of brackets, without those whose closing ones are in `omitted`.
    pub fn at_last(line: &Line, omitted: &HashSet<usize>) -> Option<Self> {
        let is_end = |leaf: &Leaf| leaf.kind == Kind::Close && !omitted.contains(&leaf.id);
        let mut from = line.leaves.len();

        loop {
            let close = line.leaves[..from].iter().rposition(is_end)?;
            let partner = line.leaves[close].partner;
            let open = line.leaves[..close].iter().position(|leaf| leaf.id == partner)?;

            // Brackets with nothing in them are of no use here.
            if open + 1 < close {
                return Self::between(line, open, close);
            }
            from = open;
        }
    }

    /// The parts around the brackets at two places.
    pub fn between(line: &Line, open: usize, close: usize) -> Option<Self> {
        let mut body = line.leaves[open + 1..close].to_vec();
        let opening = &line.leaves[open];

        // One parameter gets a comma, as several do, and so does one name of an import.
        let is_def = (line.begins_with("def") || line.begins_with("async"))
            && opening.is("(")
            && opening.is_trailer;
        let is_def = is_def || line.begins_with("from") && !line.is_inside;
        let inside = Line { leaves: body.clone(), ..Line::default() };
        if is_def && inside.outer_commas() == 0 {
            let last = body.iter().rposition(|leaf| leaf.kind != Kind::Comment);
            last.into_iter().for_each(|last| body.insert(last + 1, comma(line)));
        }

        let part = |leaves: &[Leaf]| Line {
            depth: line.depth,
            leaves: leaves.to_vec(),
            ..Line::default()
        };
        let mut body = Line { depth: line.depth + 1, is_inside: true, ..part(&body) };
        body.must_split = body.is_list(opening);

        let head = part(&line.leaves[..=open]);
        let tail = Line { is_tail: true, ..part(&line.leaves[close..]) };
        Some(Self { head, body, tail })
    }

    /// The lines, with the brackets written.
    pub fn written(mut self) -> Vec<Line> {
        if let Some(open) = self.head.leaves.last_mut().filter(|leaf| leaf.text.is_empty()) {
            open.text = "(".to_owned();
        }
        if let Some(close) = self.tail.leaves.first_mut().filter(|leaf| leaf.text.is_empty()) {
            close.text = ")".to_owned();
        }
        vec![self.head, self.body, self.tail]
    }

    /// Whether the brackets are there only for the split.
    pub fn is_optional(&self) -> bool {
        self.head.leaves.last().is_some_and(|leaf| leaf.text.is_empty())
    }
}

impl Line {
    /// How many commas stand outside of all brackets.
    pub fn outer_commas(&self) -> usize {
        self.breaks().iter().filter(|well| **well == COMMA).count()
    }

    /// Whether the things between two brackets each get a line of their own at once: those of a list and the like,
    /// and those with a comma behind the last one.
    fn is_list(&self, opening: &Leaf) -> bool {
        let Some(last) = self.leaves.last() else {
            return false;
        };
        let has_comma = last.is(",");
        let commas = self.outer_commas() - usize::from(has_comma);
        commas > 0 && (has_comma || !opening.is_trailer)
    }
}
